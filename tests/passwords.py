"""Moves a file of made-up passwords with the built program, then looks for any password left behind.

A stand-in for the internet records everything the program sends. It changes Windows' list of
trusted certificates, so it only runs on a throwaway computer.
"""
import csv, hashlib, http.server, json, os, shutil, ssl, subprocess, sys, threading, time

if not os.environ.get("CI"):
    sys.exit("This changes Windows settings. It is only for the automatic tests.")
REPORT = os.path.abspath("out/report.exe")
HOSTS = os.path.expandvars(r"%SystemRoot%\System32\drivers\etc\hosts")
DOWNLOADS = os.path.expandvars(r"%USERPROFILE%\Downloads")
MADE_UP = os.path.abspath("tests/made-up-passwords.csv")
ROWS = list(csv.DictReader(open(MADE_UP, encoding="utf-8")))
PRINTS = {hashlib.sha1(r["password"].encode()).hexdigest().upper() for r in ROWS}
# "Qz" starts every made-up secret. The others are too short or too common to search for.
SECRETS = sorted({r[k] for r in ROWS for k in ("password", "note") if len(r[k]) > 10 and r[k].startswith("Qz")})
SITES = ["tuneup-petshop.com", "www.tuneup-petshop.com", "library.tuneup-library.org", "tuneup-yes.com", "tuneup-forum.net"]
sent, bad = [], []


def check(name, got, want=True):
    print("ok   " if got == want else "WRONG", name, "" if got == want else f"= {got!r}, wanted {want!r}", flush=True)
    if got != want:
        bad.append(name)


def report(*args):
    r = subprocess.run([REPORT, *args], capture_output=True, text=True, encoding="utf-8", timeout=300)
    try:
        return json.loads(r.stdout)
    except ValueError:
        sys.exit(f"{args[0]} said: {r.stdout} {r.stderr}")


class Internet(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *a): pass

    def do_GET(self):
        host = self.headers["Host"].split(":")[0]
        body = self.rfile.read(int(self.headers.get("Content-Length") or 0))
        sent.append((host, self.path, str(self.headers) + body.decode("latin1")))
        code, answer = 404, b""
        if host == "api.pwnedpasswords.com":
            leaked = hashlib.sha1(b"password123").hexdigest().upper()
            code, answer = 200, f"{'0' * 35}:0\r\n{leaked[5:] + ':9' if self.path.endswith(leaked[:5]) else 'F' * 35 + ':0'}\r\n".encode()
        elif host == "tuneup-yes.com" or (host == "www.tuneup-petshop.com" and self.path == "/.well-known/change-password"):
            code = 200
        self.send_response(code)
        self.send_header("Content-Length", str(len(answer)))
        self.end_headers()
        self.wfile.write(answer)

    do_POST = do_PUT = do_GET


class Offline:
    """While this is open, the leak list and the made-up sites are answered here."""

    def __enter__(self):
        os.makedirs("fake", exist_ok=True)
        git = os.path.dirname(os.path.dirname(shutil.which("git")))
        openssl = shutil.which("openssl") or next(p for p in (os.path.join(git, d, "openssl.exe") for d in (r"usr\bin", r"mingw64\bin", r"clangarm64\bin")) if os.path.exists(p))
        names = ",".join("DNS:" + s for s in ["api.pwnedpasswords.com", *SITES])
        subprocess.run([openssl, "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "2", "-subj", "/CN=Tune-up test", "-addext",
                        "subjectAltName=" + names, "-keyout", "fake/key.pem", "-out", "fake/cert.pem"], check=True, capture_output=True)
        subprocess.run(["certutil", "-addstore", "Root", "fake\\cert.pem"], check=True, capture_output=True)
        self.old = open(HOSTS, "rb").read()
        with open(HOSTS, "ab") as f:
            f.write(("\r\n" + "".join(f"127.0.0.9 {n}\r\n" for n in ["api.pwnedpasswords.com", *SITES])).encode())
        subprocess.run(["ipconfig", "/flushdns"], capture_output=True)
        self.server = http.server.ThreadingHTTPServer(("127.0.0.9", 443), Internet)
        self.server.handle_error = lambda *_: None  # the program hangs up without saying goodbye, which is fine
        tls = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        tls.load_cert_chain("fake/cert.pem", "fake/key.pem")
        self.server.socket = tls.wrap_socket(self.server.socket, server_side=True)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()

    def __exit__(self, *_):
        open(HOSTS, "wb").write(self.old)
        subprocess.run(["ipconfig", "/flushdns"], capture_output=True)
        subprocess.run(["certutil", "-delstore", "Root", "Tune-up test"], capture_output=True)
        self.server.shutdown()


def left_behind(roots):
    """Files that hold one of the made-up passwords, as ordinary text or the way Windows writes it."""
    needles = [s.encode(e) for s in [*SECRETS, *[s.replace('"', '""') for s in SECRETS]] for e in ("utf-8", "utf-16-le")]
    needles += [p.encode() for p in PRINTS]
    found, looked = [], 0
    for root in roots:
        for folder, _, files in os.walk(root):
            for name in files:
                path = os.path.join(folder, name)
                try:
                    if os.path.getsize(path) > 200_000_000:
                        continue
                    data = open(path, "rb").read()
                except OSError:
                    continue
                looked += 1
                if any(n in data for n in needles):
                    found.append(path)
    return found, looked


def main():
    file = os.path.join(DOWNLOADS, "Google Passwords.csv")
    os.makedirs(DOWNLOADS, exist_ok=True)
    desktop = subprocess.run(["powershell", "-NoProfile", "-Command", "[Environment]::GetFolderPath('Desktop')"], capture_output=True, text=True).stdout.strip()

    # The real leak list.
    shutil.copy(MADE_UP, file)
    r = report("passwords", file)["report"]
    sites = {s["name"]: s for s in r["sites"]}
    check("real leak list answers", (r["unchecked"], r["unchecked_why"]), (0, ""))
    check("only the famous password is in a real leak", [s for s in sites if sites[s]["leaked"]], ["tuneup-forum.net"])
    check("reused password is noticed", sites["google.com"]["same_as"], ["tuneup-petshop.com"])

    # The real list of leaked addresses, with an address that isn't anyone's.
    forgotten = {a["name"] for a in report("forgotten", "test@example.com")}
    check("real list of leaked addresses answers", len(forgotten) > 20 and "Google" not in forgotten)

    # Everything it sends, with copies of the file beside it and in the bin.
    shutil.copy(MADE_UP, os.path.join(DOWNLOADS, "Google Passwords (1).csv"))
    binned = os.path.join(DOWNLOADS, "Thrown away.csv")
    shutil.copy(MADE_UP, binned)
    subprocess.run(["powershell", "-NoProfile", "-Command", "Add-Type -AssemblyName Microsoft.VisualBasic;"
                    f"[Microsoft.VisualBasic.FileIO.FileSystem]::DeleteFile('{binned}','OnlyErrorDialogs','SendToRecycleBin')"], check=True)
    kept = os.path.join(DOWNLOADS, "bank.csv")
    open(kept, "w").write("date,amount\n1,2\n")
    with Offline():
        moved = report("move", file)
    print("      sent:", *sorted({h + p for h, p, _ in sent}), sep="\n        ")
    others = moved["deleted"]["others"]
    check("finds the copy beside it and the one in the bin", (len(others), any(o.startswith("Thrown away.csv (in") for o in others)), (2, True))
    check("password files are gone", [f for f in os.listdir(DOWNLOADS) if "assword" in f or "Thrown" in f], [])
    check("another file is left alone", os.path.exists(kept))
    leaks = [p for h, p, _ in sent if h == "api.pwnedpasswords.com"]
    check("asks once for each different password", sorted(leaks), sorted("/range/" + p[:5] for p in PRINTS))
    check("asks sites only two things", {p.rsplit("/", 1)[1] for h, p, _ in sent if h != "api.pwnedpasswords.com"},
          {"change-password", "resource-that-should-not-exist-whose-status-code-should-not-be-200"})
    everything = "\n".join(h + p + x for h, p, x in sent)
    check("no password, name or fingerprint is sent", [s for s in [*SECRETS, "password123", "sam", *[p[5:] for p in PRINTS]] if s in everything], [])

    page = open(os.path.join(desktop, moved["page"] + ".html"), encoding="utf-8").read()
    check("a site with the standard page gets a direct link", 'href="https://www.tuneup-petshop.com/.well-known/change-password"' in page)
    check("a site that says yes to everything gets its home page", 'href="https://tuneup-yes.com/"' in page)
    check("a site without one gets its home page", 'href="https://library.tuneup-library.org/"' in page)
    check("Google's link comes from the list", 'href="https://myaccount.google.com/signinoptions/password"' in page)

    # The window test ran before this, with the same made-up passwords.
    start = time.time()
    home = os.environ["USERPROFILE"]
    canary = os.path.join(home, "AppData", "Local", "Temp", "canary.bin")
    open(canary, "wb").write(b"x" + SECRETS[0].encode("utf-16-le"))
    places = [os.path.join(home, p) for p in ("AppData", "Desktop", "Downloads", "Documents")] + [os.environ["TEMP"], desktop, "results", os.environ["SystemDrive"] + "\\$Recycle.Bin"]
    found, looked = left_behind(places)
    os.remove(canary)
    print(f"      looked in {looked} files for {time.time() - start:.0f} seconds")
    check("the search can find a password", any(f.endswith("canary.bin") for f in found))
    check("no password is left in any file", sorted({f for f in found if not f.endswith("canary.bin")}), [])


main()
if bad:
    sys.exit(f"{len(bad)} wrong: {', '.join(bad)}")
print("The password move works and leaves nothing behind.")
