# SPDX-License-Identifier: Apache-2.0
import json
import os
import re
import subprocess
import sys
from collections import defaultdict


def stale_caches(entries, pull_state):
    lineages = defaultdict(list)
    pulls = defaultdict(list)
    for entry in entries:
        ref = entry["ref"]
        if ref == "refs/heads/main":
            match = re.match(r"^(forge-l1-[a-z0-9-]+-win-x64)-", entry["key"])
            if match:
                lineages[match[1]].append(entry)
        elif match := re.fullmatch(r"refs/pull/(\d+)/merge", ref):
            pulls[match[1]].append(entry["id"])

    for number, ids in pulls.items():
        if pull_state(number) == "closed":
            yield from ids
    for lineage in lineages.values():
        lineage.sort(key=lambda entry: entry["created_at"], reverse=True)
        for stale in lineage[2:]:
            yield stale["id"]


def main():
    repo = os.environ["GH_REPO"]
    cache_path = f"repos/{repo}/actions/caches"

    def pull_state(number):
        result = subprocess.run(
            ["gh", "api", f"repos/{repo}/pulls/{number}", "--jq", ".state"],
            capture_output=True, text=True,
        )
        if result.returncode:
            print(f"Skipping PR #{number}: {result.stderr.strip()}", file=sys.stderr)
            return None
        return result.stdout.strip()

    caches = subprocess.check_output(
        ["gh", "api", "--paginate", f"{cache_path}?per_page=100",
         "--jq", ".actions_caches[] | {id, ref, key, created_at}"],
        text=True,
    )
    ids = list(stale_caches(map(json.loads, caches.splitlines()), pull_state))
    if sys.argv[1:] == ["--dry-run"]:
        print(f"Selected {len(ids)} caches: {ids}")
        return
    if sys.argv[1:] != ["--apply"]:
        sys.exit("Specify --dry-run or --apply")

    deleted = 0
    for cache_id in ids:
        result = subprocess.run(
            ["gh", "api", "--method", "DELETE", f"{cache_path}/{cache_id}"],
            capture_output=True, text=True,
        )
        if result.returncode == 0:
            deleted += 1
        elif "HTTP 404" not in result.stderr:
            sys.exit(f"Cannot delete cache {cache_id}: {result.stderr.strip()}")
    print(f"Deleted {deleted} caches, {len(ids) - deleted} already gone.")


if __name__ == "__main__":
    main()
