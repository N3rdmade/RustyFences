from pathlib import Path
import json, sys, shutil
repo=Path(sys.argv[1]); destination=Path(sys.argv[2])
here=Path(__file__).resolve().parent
build=repo/"wxt-dev-wxt/dist/chrome-mv3"
if not (build/"manifest.json").exists():
    raise RuntimeError("Unpacked Chrome build missing")
shutil.copytree(build,destination,dirs_exist_ok=True)
manifest=destination/"manifest.json"
data=json.loads(manifest.read_text(encoding="utf-8"))
data.update(key=(here/"chromium-key.txt").read_text().strip(),
            name="RustyLoot Companion",short_name="RustyLoot",
            description="RustyLoot browser companion based on Free Game Claimer.")
manifest.write_text(json.dumps(data,indent=2),encoding="utf-8")
shutil.copyfile(repo/"LICENSE",destination/"LICENSE")
shutil.copyfile(repo/"wxt-dev-wxt/RUSTYLOOT-NOTICE.md",destination/"RUSTYLOOT-NOTICE.md")
