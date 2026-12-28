"""Sets up a real Firefox with the built program, checks that it behaves, then undoes it.

It changes settings and removes Firefox, so it only runs on a throwaway computer.
"""
import glob, http.server, json, os, shutil, socket, subprocess, sys, threading, time, winreg
from selenium import webdriver
from selenium.webdriver.firefox.options import Options
from selenium.webdriver.firefox.service import Service

if not os.environ.get("CI"):
    sys.exit("This changes Windows settings. It is only for the automatic tests.")
REPORT = os.path.abspath("out/report.exe")
RULES = r"HKLM\SOFTWARE\Policies"
POLICY = r"SOFTWARE\Policies\Mozilla\Firefox"
HOSTS = os.path.expandvars(r"%SystemRoot%\System32\drivers\etc\hosts")
PROFILES = os.path.expandvars(r"%APPDATA%\Mozilla\Firefox")
UBLOCK, BITWARDEN = "uBlock0@raymondhill.net", "{446900e4-71c2-419f-a6a7-df9c091e268b}"
ALL = "bitwarden,logins,ublock,scams,notifications,https"
bad = []


def check(name, got, want=True):
    print("ok   " if got == want else "WRONG", name, "" if got == want else f"= {got!r}, wanted {want!r}", flush=True)
    if got != want:
        bad.append(name)


def report(*args):
    r = subprocess.run([REPORT, *args], capture_output=True, text=True, encoding="utf-8", timeout=1200)
    return r.stdout.strip()


def rules():
    # The key itself is listed too, so an empty key left behind is noticed.
    return subprocess.run(["reg", "query", RULES, "/s"], capture_output=True, text=True).stdout


def state(setup):
    return {o["item"]: o["state"] for o in setup["offers"]}


def firefox_exe():
    for base in ("ProgramFiles", "LOCALAPPDATA"):
        p = os.path.join(os.environ[base], "Mozilla Firefox", "firefox.exe")
        if os.path.isfile(p):
            return p


def close_firefox():
    # Politely, so it saves its files.
    subprocess.run(["taskkill", "/im", "firefox.exe"], capture_output=True)
    for _ in range(40):
        if "firefox.exe" not in subprocess.run(["tasklist"], capture_output=True, text=True).stdout.lower():
            return
        time.sleep(.5)
    subprocess.run(["taskkill", "/f", "/im", "firefox.exe"], capture_output=True)
    time.sleep(2)


def driver(prefs=()):
    o = Options()
    o.binary_location = firefox_exe()
    o.add_argument("-headless")
    for k, v in dict(prefs).items():
        o.set_preference(k, v)
    d = webdriver.Firefox(options=o, service=Service(service_args=["--allow-system-access"]))
    d.set_page_load_timeout(45)
    return d


def visit(d, url):
    try:
        d.get(url)
    except Exception:
        pass
    # A page that sends you on to the next one has no address for a moment.
    for _ in range(20):
        now = d.execute_script("return document.documentURI")
        if now: return now
        time.sleep(.5)
    return ""


SETTINGS = """
const done = arguments[0], P = Services.prefs;
const p = n => { try { const t = P.getPrefType(n); return t == 128 ? P.getBoolPref(n) : t == 64 ? P.getIntPref(n) : P.getStringPref(n) } catch (e) { return null } };
const { AddonManager } = ChromeUtils.importESModule("resource://gre/modules/AddonManager.sys.mjs");
AddonManager.getAddonsByTypes(["extension"]).then(a => done({
  mode: p("network.trr.mode"), notif: p("permissions.default.desktop-notification"), https: p("dom.security.https_only_mode"),
  saves: p("signon.rememberSignons"), locked: P.prefIsLocked("signon.rememberSignons"),
  addons: a.filter(x => x.isActive && !x.isBuiltin).map(x => x.id) }));
"""


def settings(d):
    d.set_context("chrome")
    out = d.execute_async_script(SETTINGS)
    d.set_context("content")
    return out


def addons_on_disk():
    found = set()
    for f in glob.glob(PROFILES + r"\Profiles\*\extensions.json"):
        try:
            found |= {a["id"] for a in json.load(open(f, encoding="utf-8"))["addons"]}
        except (ValueError, OSError):
            pass
    return found & {UBLOCK, BITWARDEN}


# -- hotel Wi-Fi: nothing answers except the sign-in page --------------------
class Hotel(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a): pass

    def do_GET(self):
        host = self.headers["Host"].split(":")[0]
        if host == "detect.test" or self.path == "/hop":
            self.send_response(302)
            self.send_header("Location", "http://login.hotel.test:8080/" + ("hop" if host == "detect.test" else "login"))
            self.send_header("Content-Length", "0")
            return self.end_headers()
        page = b'<link rel=stylesheet href="http://cdn.hotel.test:8080/a.css"><title>Hotel sign-in</title>'
        self.send_response(200)
        self.send_header("Content-Type", "text/css" if host == "cdn.hotel.test" else "text/html")
        self.send_header("Content-Length", str(0 if host == "cdn.hotel.test" else len(page)))
        self.end_headers()
        if host != "cdn.hotel.test":
            self.wfile.write(page)


def hotel(ublock):
    old = open(HOSTS, "rb").read()
    silent = socket.create_server(("127.0.0.7", 443), backlog=50)  # accepts, but never answers, like a hotel that blocks Quad9
    server = http.server.ThreadingHTTPServer(("127.0.0.6", 8080), Hotel)  # Windows itself holds port 80 on some of these machines
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        with open(HOSTS, "ab") as f:
            f.write(b"\r\n127.0.0.6 detect.test login.hotel.test cdn.hotel.test\r\n127.0.0.7 dns.quad9.net\r\n")
        subprocess.run(["ipconfig", "/flushdns"], capture_output=True)
        d = driver({"network.captive-portal-service.enabled": True, "captivedetect.canonicalURL": "http://detect.test:8080/canonical.html",
                    "network.trr.exclude-etc-hosts": False})
        try:
            # It can't download itself here, and it's what used to hold up the sign-in page.
            d.install_addon(ublock, temporary=False)
            check("uBlock Origin is in place", UBLOCK in settings(d)["addons"])
            time.sleep(5)
            d.set_context("chrome")
            d.execute_script('Cc["@mozilla.org/network/captive-portal-service;1"].getService(Ci.nsICaptivePortalService).recheckCaptivePortal()')
            time.sleep(3)
            check("Firefox notices the sign-in page", d.execute_script(
                'return Cc["@mozilla.org/network/captive-portal-service;1"].getService(Ci.nsICaptivePortalService).state'), 3)
            start, title = time.time(), ""
            d.execute_script("CaptivePortalWatcher.ensureCaptivePortalTab()")
            while time.time() - start < 30 and title != "Hotel sign-in":
                title = d.execute_script("return gBrowser.selectedTab.label")
                time.sleep(.3)
            print(f"      sign-in page after {time.time() - start:.1f} seconds")
            check("hotel sign-in page opens", title, "Hotel sign-in")
        finally:
            d.quit()
    finally:
        open(HOSTS, "wb").write(old)
        server.shutdown()
        silent.close()
        subprocess.run(["ipconfig", "/flushdns"], capture_output=True)


def main():
    close_firefox()
    if firefox_exe():
        subprocess.run([os.path.join(os.path.dirname(firefox_exe()), "uninstall", "helper.exe"), "/S"])
        for _ in range(60):
            if not firefox_exe(): break
            time.sleep(1)
    shutil.rmtree(PROFILES, ignore_errors=True)
    before = rules()

    s = json.loads(report("setup"))
    check("sees that Firefox is missing", s["firefox"], "missing")
    check("everything can be added", set(state(s).values()), {"ready"})
    check("signature: Microsoft's file isn't Mozilla's", report("signer", os.path.expandvars(r"%SystemRoot%\explorer.exe")).startswith("Microsoft"))
    check("signature: unsigned file is refused", report("signer", REPORT).startswith("signature not trusted"))

    start = time.time()
    check("installs Firefox and switches things on", report("on", "bitwarden,logins,ublock,scams,notifications"), "done")
    print(f"      took {time.time() - start:.0f} seconds; {subprocess.run([firefox_exe(), '--version'], capture_output=True, text=True).stdout.strip()}")
    check("installer cleaned up", os.path.exists(os.path.expandvars(r"%ProgramFiles%\CyberClutterCleaner setup")), False)
    s = json.loads(report("setup"))
    check("Firefox is ready", s["firefox"], "ready")
    check("shows what's on", state(s), dict(scams="ours", ublock="ours", notifications="ours", bitwarden="ours", logins="ours", https="ready"))

    d = driver()
    try:
        for _ in range(60):
            now = settings(d)
            if {UBLOCK, BITWARDEN} <= set(now["addons"]): break
            time.sleep(1)
        check("add-ons arrive", {UBLOCK, BITWARDEN} <= set(now["addons"]))
        check("settings are on", (now["mode"], now["notif"], now["https"]), (3, 2, False))
        check("Firefox doesn't save passwords", (now["saves"], now["locked"]), (False, True))
        # The person may still have to export the ones already in Firefox.
        check("saved passwords can still be opened", visit(d, "about:logins"), "about:logins")
        ordinary = visit(d, "https://example.com/")
        check("ordinary site opens", ordinary, "https://example.com/")
        blocked = visit(d, "http://isitblocked.org/")
        print("      blocked address shows", blocked[:120])
        check("scam test site stays blocked", blocked.startswith("about:neterror?e=dnsNotFound"))
        time.sleep(2)
        heading = d.execute_script("return document.querySelector('h1').textContent")
        check("the page says what the app promises", "having trouble finding that site" in heading)
        d.save_screenshot("results/blocked.png")
        ublock = os.path.abspath("ublock.xpi")
        shutil.copy(os.path.join(d.capabilities["moz:profile"], "extensions", UBLOCK + ".xpi"), ublock)
    finally:
        d.quit()
    hotel(ublock)

    # The way a person does it: their own Firefox, their own profile.
    subprocess.run([REPORT, "open", "firefox"])
    for _ in range(90):
        if len(addons_on_disk()) == 2: break
        time.sleep(1)
    check("add-ons arrive in the person's own Firefox", len(addons_on_disk()), 2)
    check("the import page opens", opens("firefoximport", "Settings"))
    picture("import")
    check("the blocked address opens", opens("blockedtest", "Server Not Found"))
    check("undo waits for Firefox to be closed", report("off", ALL).startswith("Firefox is open"))
    close_firefox()
    check("undo", report("off", ALL), "done")
    check("rules are exactly as before", rules(), before)
    check("undo record is gone", subprocess.run(["reg", "query", r"HKLM\SOFTWARE\CyberClutterCleaner"], capture_output=True).returncode, 1)
    subprocess.run([REPORT, "open", "firefox"])
    time.sleep(15)
    close_firefox()
    check("add-ons are gone", addons_on_disk(), set())
    d = driver()
    try:
        now = settings(d)
        check("Firefox is back to normal", (now["mode"], now["notif"], now["addons"]), (0, 0, []))
        # The test driver turns password saving off by itself, so what counts is that nothing holds it there.
        check("Firefox may save passwords again", now["locked"], False)
        check("the test site opens again", visit(d, "http://isitblocked.org/").startswith("http"))
    finally:
        d.quit()

    # A workplace's rules, in their own odd layout.
    with winreg.CreateKeyEx(winreg.HKEY_LOCAL_MACHINE, POLICY, 0, winreg.KEY_WRITE | winreg.KEY_WOW64_64KEY) as k:
        winreg.SetValueEx(k, "ExtensionSettings", 0, winreg.REG_MULTI_SZ, ['{ "work@example" :', '{"installation_mode":"allowed"} }'])
        winreg.SetValueEx(k, "HttpsOnlyMode", 0, winreg.REG_SZ, "allowed")
    work = rules()
    check("workplace choice is left alone", state(json.loads(report("setup")))["https"], "managed")
    check("adds beside a workplace's rules", report("on", ALL), "done")
    check("workplace add-on is kept", "work@example" in rules() and UBLOCK in rules())
    check("undo beside a workplace's rules", report("off", ALL), "done")
    check("workplace rules are exactly as before", rules(), work)


def opens(page, title):
    """The button works even while Firefox still shows its first welcome."""
    subprocess.run([REPORT, "open", page])
    for _ in range(20):
        time.sleep(1)
        now = subprocess.run(["powershell", "-NoProfile", "-Command", "(Get-Process firefox | Where-Object MainWindowTitle).MainWindowTitle"],
                             capture_output=True, text=True).stdout
        if title in now: return True
    print("      the window says", ascii(now.strip()))
    print("      and the page:", ascii(page_text())[:1500])
    picture("not-" + page)
    return False


def page_text():
    """What a screen reader gets from the front Firefox window."""
    return subprocess.run(["powershell", "-NoProfile", "-Command", "Add-Type -A UIAutomationClient, UIAutomationTypes;"
        "$w=(Get-Process firefox | Where-Object MainWindowTitle | Select-Object -First 1).MainWindowHandle;"
        "$ui=[Windows.Automation.AutomationElement];$find={$ui::FromHandle($w).FindAll('Descendants',[Windows.Automation.Condition]::TrueCondition)};"
        "& $find | Out-Null;Start-Sleep 3;"  # Firefox only starts answering once it's been asked.
        "(& $find | ForEach-Object {$_.Current.Name} | Where-Object {$_} | Select-Object -Unique) -join ' | '"],
        capture_output=True, text=True).stdout.strip()


def picture(name):
    subprocess.run(["powershell", "-NoProfile", "-Command", "Add-Type -A System.Windows.Forms, System.Drawing;"
        "$b=[Windows.Forms.SystemInformation]::VirtualScreen;$i=New-Object Drawing.Bitmap $b.Width,$b.Height;"
        "[Drawing.Graphics]::FromImage($i).CopyFromScreen($b.Location,[Drawing.Point]::Empty,$b.Size);"
        f"$i.Save(\"$pwd/results/{name}.png\")"])


os.makedirs("results", exist_ok=True)
main()
if bad:
    sys.exit(f"{len(bad)} wrong: {', '.join(bad)}")
print("Firefox setup and undo work.")
