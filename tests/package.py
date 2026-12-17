"""Verify a local unsigned .oiplugin against the files that were built."""
import json
from pathlib import Path
import sys
import tomllib
import zipfile

root = Path(__file__).resolve().parents[1]
src = root / "plugin"
package = Path(sys.argv[1])
meta = tomllib.loads((src / "plugin.toml").read_text())
crate = tomllib.loads((root / "Cargo.toml").read_text())["package"]
assert meta["version"] == crate["version"]
assert meta["id"] == "fidelee." + crate["name"]
assert meta["name"] == "Convert-YML-And-Properties"
assert package.name == f'{meta["id"]}-{meta["version"]}.oiplugin'
assert set(meta["capabilities"]["required"]) == {"project.read", "project.write"}
contrib = meta["contributes"]
assert {m["menu"] for m in contrib["menus"]} == {
    "projectView.context", "editor.context", "editorTab.context"
}
assert all(m["command"] == "convert" for m in contrib["menus"])
schema = contrib["settings"]["schema"]
expected = {"plugin.toml", "README.md", "LICENSE", "NOTICE.md", meta["icon"], meta["wasm"], schema}
with zipfile.ZipFile(package) as archive:
    assert archive.testzip() is None
    assert sorted(archive.namelist()) == sorted(expected), archive.namelist()
    for name in expected:
        assert archive.read(name) == (src / name).read_bytes(), name
    component = archive.read(meta["wasm"])
    assert component.startswith(b"\x00asm\x0d\x00\x01\x00")
    assert component == (root / "target/wasm32-wasip2/release" / meta["wasm"]).read_bytes()
    settings = json.loads(archive.read(schema))["properties"]
    assert {k: v["default"] for k, v in settings.items()} == {
        "indent": "2", "extension": "yml", "infer": True, "indices": True
    }
print(f"Verified {package.name} ({package.stat().st_size:,} bytes)")
