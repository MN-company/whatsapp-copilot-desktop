"""Publish the checksum-pinned upstream UI as a clearly labeled baseline.
No Copilot credentials or account state belong in this artifact."""
import hashlib, json, pathlib, shutil, tempfile, urllib.request, zipfile
URL = "https://github.com/oxidezap/client/releases/download/nightly/oxidezap-nightly-web.zip"
SHA256 = "3263965beac49d2f17443eaad0e3f3f91fd9d72000497aba0a8ea726dd5c86f3"
COMMIT = "429db1a2ee734f929f5e88e195c38aa9b1669399"
with tempfile.TemporaryDirectory() as td:
    root = pathlib.Path(td)
    archive = root / "bundle.zip"
    req = urllib.request.Request(URL, headers={"User-Agent": "CopilotDesktopBaseline/1"})
    with urllib.request.urlopen(req, timeout=90) as response, archive.open("wb") as target:
        shutil.copyfileobj(response, target)
    if hashlib.sha256(archive.read_bytes()).hexdigest() != SHA256:
        raise SystemExit("Upstream archive digest changed; refusing to publish.")
    unpack = root / "unpacked"
    unpack.mkdir()
    with zipfile.ZipFile(archive) as z:
        if sum(x.file_size for x in z.infolist()) > 300_000_000:
            raise SystemExit("Archive size exceeds bound")
        for item in z.infolist():
            dest = (unpack / item.filename).resolve()
            if not dest.is_relative_to(unpack.resolve()) or (item.external_attr >> 16) & 0o170000 == 0o120000:
                raise SystemExit("Unsafe archive entry")
        z.extractall(unpack)
    candidates = [p.parent for p in unpack.rglob("index.html") if any(p.parent.glob("*.wasm"))]
    if len(candidates) != 1:
        raise SystemExit("Could not identify one complete WASM client")
    out = pathlib.Path("public")
    shutil.copytree(candidates[0], out, dirs_exist_ok=True)
    index = out / "index.html"
    html = index.read_text(encoding="utf-8")
    import re
    html = re.sub(r"<title>.*?</title>", "<title>WhatsApp Copilot — upstream baseline</title>", html, count=1, flags=re.S)
    index.write_text(html, encoding="utf-8")
    (out / "build-info.json").write_text(json.dumps({
        "kind": "upstream-baseline", "upstream": "oxidezap/client", "commit": COMMIT,
        "sha256": SHA256, "copilot_ai_integrated": False,
        "fork": "https://github.com/MN-company/whatsapp-copilot-desktop"
    }, indent=2))
    print("Verified upstream WASM bundle; Copilot integration not yet included.")
