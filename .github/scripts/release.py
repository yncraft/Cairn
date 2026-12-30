# SPDX-License-Identifier: Apache-2.0
import json
import os
import re
import subprocess
import sys
import tempfile
import uuid
from datetime import datetime, timezone
from pathlib import Path


def product_version(version):
    parts = version.split(".")
    if len(parts) != 3 or any(not re.fullmatch(r"0|[1-9][0-9]*", part) for part in parts):
        sys.exit(f"Unsupported product version: {version}")
    major, minor, patch = map(int, parts)
    if major > 255 or minor > 255 or patch > 65535:
        sys.exit(f"Product version {version} exceeds MSI limits")
    return major, minor, patch


def section(text, heading):
    match = re.search(rf"^## {heading}\r?$", text, re.MULTILINE)
    if not match:
        sys.exit(f"Missing changelog section: {heading}")
    end = re.compile(r"^## ", re.MULTILINE).search(text, match.end())
    tail = end.start() if end else len(text)
    body = re.sub(r"<!--.*?-->", "", text[match.end():tail], flags=re.DOTALL).strip()
    return text[:match.end()].rstrip("\r\n"), body, text[tail:]


def release_notes(text, version):
    _, notes, _ = section(text, rf"\[{re.escape(version)}\] - \d{{4}}-\d{{2}}-\d{{2}}")
    if not notes:
        sys.exit(f"Empty release notes for {version}")
    return notes


def api(path):
    result = subprocess.run(
        ["gh", "api", f"repos/{os.environ['GH_REPO']}/{path}"],
        capture_output=True, text=True, timeout=60,
    )
    if result.returncode:
        if "HTTP 404" in result.stderr:
            return None
        sys.exit(result.stderr.strip())
    return json.loads(result.stdout)


def plan(text, version):
    major, minor, patch = product_version(version)
    _, pending, _ = section(text, "Unreleased")
    if pending:
        subprocess.run(
            ["git", "-c", "credential.helper=!gh auth git-credential", "fetch",
             "--no-tags", "--depth=1", "origin", "refs/heads/main"],
            check=True,
        )
        if subprocess.check_output(
            ["git", "diff", "--name-only", "HEAD", "FETCH_HEAD", "--", "CHANGELOG.md", "desktop/nsh.json"]
        ):
            return {"mode": "noop"}
        version = f"{major}.{minor}.{patch + 1}"
        product_version(version)
    tag = f"v{version}"
    if api(f"git/ref/tags/{tag}") is not None:
        if pending:
            sys.exit(f"Target release tag {tag} already exists")
        return {"mode": "noop"}
    if not pending:
        if os.environ["GITHUB_EVENT_NAME"] == "push":
            previous = subprocess.check_output(
                ["gh", "api", f"repos/{os.environ['GH_REPO']}/contents/desktop/nsh.json?ref={os.environ['PUSH_BASE']}",
                 "-H", "Accept: application/vnd.github.raw+json"]
            )
            if json.loads(previous)["version"] == version:
                return {"mode": "noop"}
        release_notes(text, version)
    return {"mode": "prepare_pr" if pending else "tag_release", "version": version, "tag": tag}


def published_build():
    release = api("releases/latest")
    if release is None:
        subprocess.run(["gh", "api", "--silent", f"repos/{os.environ['GH_REPO']}"], check=True)
        return 0
    if not any(a["name"] == "latest.json" for a in release["assets"]):
        return 0
    with tempfile.TemporaryDirectory() as tmp:
        subprocess.run(
            ["gh", "release", "download", release["tag_name"], "--repo", os.environ["GH_REPO"],
             "--pattern", "latest.json", "--dir", tmp],
            check=True, timeout=60,
        )
        manifest = json.loads((Path(tmp) / "latest.json").read_text(encoding="utf-8"))
        return int((manifest.get("package") or {}).get("build", 0))


def prepare(text, manifest, version, date, latest_build):
    head, notes, tail = section(text, "Unreleased")
    if not notes:
        sys.exit("No entries under Unreleased")
    manifest["version"] = version
    manifest["build"] = max(int(manifest.get("build", 0)), latest_build) + 1
    changelog = f"{head}\n\n## [{version}] - {date}\n\n{notes}\n"
    if tail:
        changelog += "\n" + tail.rstrip("\n") + "\n"
    return changelog, notes


def metadata(text, version, tag):
    product_version(version)
    if tag != f"v{version}":
        sys.exit(f"Tag {tag} does not match desktop/nsh.json v{version}")
    return {"tag": tag, "release_notes": release_notes(text, version)}


def source_revision(root):
    revision = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=root, text=True).strip()
    if os.environ["GITHUB_EVENT_NAME"] != "workflow_dispatch" or revision == os.environ["GITHUB_SHA"]:
        return revision
    path = f"repos/{os.environ['GH_REPO']}/compare/{revision}...{os.environ['GITHUB_SHA']}?per_page=1"
    status = subprocess.check_output(["gh", "api", path, "--jq", ".status"], text=True).strip()
    if status != "ahead":
        sys.exit(f"Source {revision} is outside the selected main history")
    return revision


def main():
    operation = sys.argv[1]
    if operation == "verify-source":
        source_revision(Path(sys.argv[2]))
        return
    root = Path(sys.argv[2]) if operation == "metadata" else Path(".")
    app = root / "desktop/nsh.json"
    changelog = root / "CHANGELOG.md"
    manifest = json.loads(app.read_text(encoding="utf-8"))
    text = changelog.read_text(encoding="utf-8")
    if operation == "prepare":
        version = os.environ["NEXT_VERSION"]
        date = datetime.now(timezone.utc).date().isoformat()
        updated, notes = prepare(text, manifest, version, date, published_build())
        app.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
        changelog.write_text(updated, encoding="utf-8")
        body = Path(os.environ["RUNNER_TEMP"]) / "release-pr-body.md"
        body.write_text(
            f"## Release v{version}\n\n{notes}\n\n"
            f"Merging this pull request tags v{version} and publishes the Windows release.\n",
            encoding="utf-8",
        )
        return
    if operation == "plan":
        fields = plan(text, manifest["version"])
    elif operation == "metadata":
        fields = metadata(text, manifest["version"], os.environ["RELEASE_TAG"])
        fields["revision"] = source_revision(root)
    else:
        sys.exit(f"Unknown release operation: {operation}")
    with Path(os.environ["GITHUB_OUTPUT"]).open("a", encoding="utf-8") as output:
        for name, value in fields.items():
            delimiter = uuid.uuid4().hex
            output.write(f"{name}<<{delimiter}\n{value}\n{delimiter}\n")


if __name__ == "__main__":
    main()
