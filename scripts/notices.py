#!/usr/bin/env python3
"""Third-party licence texts. Run it after changing dependencies or SDKs: it writes
THIRD-PARTY.txt, which native/CMakeLists.txt puts into the macOS plug-ins."""
import json
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
OFFLINE = ["--offline"] if sys.platform == "darwin" else []


def third_party(sdk: pathlib.Path, triple: str) -> str:
    """Licence texts for every non-workspace crate in the shipped packages and
    for the external SDKs compiled into the bundles."""
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--format-version", "1", *OFFLINE, "--filter-platform", triple], cwd=ROOT))
    packages = {p["id"]: p for p in metadata["packages"]}
    nodes = {n["id"]: n for n in metadata["resolve"]["nodes"]}
    roots = [p["id"] for p in packages.values() if p["name"] in ("dw303-native", "dw303-clap", "dw303-standalone")]
    seen, stack = set(), list(roots)
    while stack:
        current = stack.pop()
        if current in seen:
            continue
        seen.add(current)
        for dep in nodes[current]["deps"]:
            if any(kind["kind"] is None for kind in dep["dep_kinds"]):
                stack.append(dep["pkg"])
    sections = ["STONAE 303 is based on DW-303 (https://github.com/mo0kid/DW-303) and licensed, like it, under the\n"
                "GNU General Public License v3.0 or later (LICENSE.txt).\n"
                "Source code: https://github.com/alessandrostone/STONAE-303",
                "RAVET (https://github.com/mo0kid/ravet) is licensed under the GNU General Public License v3.0."]
    for package in sorted((packages[i] for i in seen), key=lambda p: (p["name"], p["version"])):
        if package["source"] is None or package["name"].startswith("ravet-"):
            continue  # DW-303 and RAVET crates, covered above
        directory = pathlib.Path(package["manifest_path"]).parent
        texts = sorted(f for f in directory.iterdir()
                       if f.is_file() and f.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE")))
        # Crates that ship no licence file: record the SPDX choice and authors.
        body = "\n\n".join(f.read_text(errors="replace").strip() for f in texts) or (
            f"License: {package['license']}\nAuthors: {', '.join(package['authors']) or 'see repository'}\n"
            f"Source: {package.get('repository') or 'https://crates.io/crates/' + package['name']}")
        sections.append(f"{package['name']} {package['version']} ({package['license']})\n\n{body}")
    licences = [("Steinberg VST3 SDK", "vst3/LICENSE.txt")]
    if "apple" in triple:
        licences += [("Apple AudioUnitSDK", "AudioUnitSDK/LICENSE.txt"), ("LV2", "lv2/COPYING")]
    elif "windows" in triple:
        licences += [("Microsoft Edge WebView2 SDK (WebView2Loader.dll)", "WebView2/LICENSE.txt")]
    else:
        licences += [("LV2", "lv2/COPYING")]
    for title, path in licences:
        if (sdk / path).exists():
            sections.append(f"{title}\n\n{(sdk / path).read_text(errors='replace').strip()}")
    sections.append("Roboto Condensed (panel lettering) and Barlow Condensed (logo)\n\n"
                    + (ROOT / "editor/fonts/OFL.txt").read_text(encoding="utf-8").strip())
    if "apple" in triple:
        sections.append("Avid AAX SDK\n\nUsed under the terms of the GNU General Public License v3, as offered in the SDK headers.")
    return ("\n\n" + "=" * 78 + "\n\n").join(sections) + "\n"


if __name__ == "__main__":
    text = third_party(ROOT / "target/sdks", "aarch64-apple-darwin")
    (ROOT / "THIRD-PARTY.txt").write_text(text, encoding="utf-8")
