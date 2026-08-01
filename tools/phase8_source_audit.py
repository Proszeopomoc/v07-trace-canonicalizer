#!/usr/bin/env python3
"""Cross-platform Phase 8 Rust source audit for GitHub Actions.

This program measures build/test command wall time only. It does not claim
compression or decoding throughput. It uses only the Python standard library.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import platform
import re
import shutil
import subprocess
import sys
import time
import traceback
from pathlib import Path
from typing import Any, Iterable


TEXT_EXTENSIONS = {
    ".rs", ".toml", ".lock", ".yml", ".yaml", ".py", ".md", ".json",
    ".ps1", ".sh", ".txt",
}
FIXTURE_EXTENSIONS = {
    ".bin", ".g123", ".v07t", ".csv", ".jsonl", ".json", ".txt", ".trace",
}
EXCLUDED_PARTS = {".git", "target", "__pycache__"}


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest().upper()


def write_text_exact(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8", newline="\n")


def write_json(path: Path, value: Any) -> None:
    write_text_exact(
        path,
        json.dumps(value, indent=2, ensure_ascii=False, sort_keys=False) + "\n",
    )


def relative_posix(path: Path, root: Path) -> str:
    return path.relative_to(root).as_posix()


def tracked_worktree_clean(repo: Path) -> bool:
    for args in (
        ["git", "diff", "--quiet", "--"],
        ["git", "diff", "--cached", "--quiet", "--"],
    ):
        result = subprocess.run(args, cwd=repo, check=False)
        if result.returncode != 0:
            return False
    return True


def run_command(
    *,
    name: str,
    args: list[str],
    cwd: Path,
    logs_dir: Path,
    env: dict[str, str],
    allow_failure: bool = False,
) -> dict[str, Any]:
    log_path = logs_dir / f"{name}.log"
    started = time.perf_counter()
    process = subprocess.run(
        args,
        cwd=cwd,
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        encoding="utf-8",
        errors="replace",
        check=False,
    )
    wall_seconds = time.perf_counter() - started
    output = process.stdout or ""
    write_text_exact(log_path, output)

    receipt = {
        "name": name,
        "argv": args,
        "exit_code": process.returncode,
        "wall_seconds": round(wall_seconds, 6),
        "log": str(log_path),
        "log_bytes": log_path.stat().st_size,
        "log_sha256": sha256_file(log_path),
    }

    print(
        f"COMMAND={name} EXIT_CODE={process.returncode} "
        f"WALL_SECONDS={receipt['wall_seconds']}"
    )

    if process.returncode != 0 and not allow_failure:
        raise RuntimeError(
            f"Command failed: {name}; exit={process.returncode}; log={log_path}"
        )

    return receipt


def command_text(
    args: list[str],
    *,
    cwd: Path,
    env: dict[str, str],
    allow_failure: bool = False,
) -> dict[str, Any]:
    started = time.perf_counter()
    process = subprocess.run(
        args,
        cwd=cwd,
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        encoding="utf-8",
        errors="replace",
        check=False,
    )
    value = {
        "argv": args,
        "exit_code": process.returncode,
        "wall_seconds": round(time.perf_counter() - started, 6),
        "output": process.stdout or "",
    }
    if process.returncode != 0 and not allow_failure:
        raise RuntimeError(
            f"Command failed: {' '.join(args)}; "
            f"exit={process.returncode}; output={value['output']}"
        )
    return value


def iter_repo_files(repo: Path) -> Iterable[Path]:
    for path in sorted(repo.rglob("*")):
        if not path.is_file():
            continue
        relative_parts = path.relative_to(repo).parts
        if any(part in EXCLUDED_PARTS for part in relative_parts):
            continue
        yield path


def inventory_repository(repo: Path) -> list[dict[str, Any]]:
    inventory: list[dict[str, Any]] = []
    for path in iter_repo_files(repo):
        line_count: int | None = None
        if path.suffix.lower() in TEXT_EXTENSIONS:
            try:
                line_count = len(
                    path.read_text(encoding="utf-8", errors="replace").splitlines()
                )
            except OSError:
                line_count = None
        inventory.append(
            {
                "path": relative_posix(path, repo),
                "bytes": path.stat().st_size,
                "extension": path.suffix.lower(),
                "line_count": line_count,
                "sha256": sha256_file(path),
            }
        )
    return inventory


PUBLIC_SYMBOL_RE = re.compile(
    r"^pub(?:\([^)]+\))?\s+(?:async\s+)?(?:unsafe\s+)?"
    r"(?:fn|struct|enum|trait|type|const|static|mod)\s+"
)
TEST_RE = re.compile(r"^\s*(?:pub\s+)?fn\s+test_|^\s*#\[(?:tokio::)?test\]")


def rust_source_map(
    repo: Path, search_terms: list[str]
) -> dict[str, Any]:
    public_symbols: list[dict[str, Any]] = []
    test_symbols: list[dict[str, Any]] = []
    keyword_matches: list[dict[str, Any]] = []
    rust_files = [
        path for path in iter_repo_files(repo) if path.suffix.lower() == ".rs"
    ]

    lowered_terms = [(term, term.lower()) for term in search_terms]

    for path in rust_files:
        relative = relative_posix(path, repo)
        lines = path.read_text(encoding="utf-8", errors="replace").splitlines()

        for line_number, line in enumerate(lines, start=1):
            stripped = line.strip()
            if PUBLIC_SYMBOL_RE.match(stripped):
                public_symbols.append(
                    {"path": relative, "line": line_number, "text": stripped}
                )
            if TEST_RE.match(stripped):
                test_symbols.append(
                    {"path": relative, "line": line_number, "text": stripped}
                )

            lowered = stripped.lower()
            for original, lowered_term in lowered_terms:
                if lowered_term in lowered:
                    keyword_matches.append(
                        {
                            "path": relative,
                            "line": line_number,
                            "term": original,
                            "text": stripped,
                        }
                    )

    return {
        "rust_file_count": len(rust_files),
        "public_symbols": public_symbols,
        "test_symbols": test_symbols,
        "keyword_matches": keyword_matches,
    }


def fixture_inventory(repo: Path) -> list[dict[str, Any]]:
    fixtures: list[dict[str, Any]] = []
    for path in iter_repo_files(repo):
        rel = relative_posix(path, repo)
        lower_parts = {part.lower() for part in path.relative_to(repo).parts}
        is_fixture_path = bool(
            lower_parts.intersection(
                {"fixture", "fixtures", "testdata", "sample", "samples"}
            )
        )
        if not is_fixture_path and path.suffix.lower() not in FIXTURE_EXTENSIONS:
            continue
        fixtures.append(
            {
                "path": rel,
                "bytes": path.stat().st_size,
                "sha256": sha256_file(path),
            }
        )
    return fixtures


def workflow_inventory(repo: Path) -> list[dict[str, Any]]:
    workflow_dir = repo / ".github" / "workflows"
    if not workflow_dir.is_dir():
        return []
    result: list[dict[str, Any]] = []
    for path in sorted(workflow_dir.iterdir()):
        if not path.is_file():
            continue
        result.append(
            {
                "path": relative_posix(path, repo),
                "bytes": path.stat().st_size,
                "sha256": sha256_file(path),
                "content": path.read_text(encoding="utf-8", errors="replace"),
            }
        )
    return result


def best_effort_probe(
    *,
    name: str,
    args: list[str],
    repo: Path,
    env: dict[str, str],
) -> dict[str, Any]:
    try:
        return {"name": name, **command_text(args, cwd=repo, env=env, allow_failure=True)}
    except OSError as exc:
        return {
            "name": name,
            "argv": args,
            "exit_code": None,
            "wall_seconds": 0.0,
            "output": "",
            "error": str(exc),
        }


def hardware_manifest(repo: Path, env: dict[str, str]) -> dict[str, Any]:
    probes: list[dict[str, Any]] = []
    system = platform.system().lower()

    if system == "linux":
        probes.extend(
            [
                best_effort_probe(name="lscpu", args=["lscpu"], repo=repo, env=env),
                best_effort_probe(
                    name="memory",
                    args=["bash", "-lc", "cat /proc/meminfo"],
                    repo=repo,
                    env=env,
                ),
                best_effort_probe(
                    name="storage",
                    args=["df", "-hT", "."],
                    repo=repo,
                    env=env,
                ),
            ]
        )
    elif system == "darwin":
        probes.extend(
            [
                best_effort_probe(
                    name="cpu_brand",
                    args=["sysctl", "-n", "machdep.cpu.brand_string"],
                    repo=repo,
                    env=env,
                ),
                best_effort_probe(
                    name="memory",
                    args=["sysctl", "-n", "hw.memsize"],
                    repo=repo,
                    env=env,
                ),
                best_effort_probe(
                    name="cpu_count",
                    args=["sysctl", "-n", "hw.ncpu"],
                    repo=repo,
                    env=env,
                ),
                best_effort_probe(
                    name="storage",
                    args=["df", "-h", "."],
                    repo=repo,
                    env=env,
                ),
            ]
        )
    elif system == "windows":
        powershell = shutil.which("pwsh") or shutil.which("powershell")
        if powershell:
            probes.append(
                best_effort_probe(
                    name="windows_cim",
                    args=[
                        powershell,
                        "-NoProfile",
                        "-Command",
                        (
                            "$cpu=Get-CimInstance Win32_Processor|"
                            "Select-Object Name,NumberOfCores,"
                            "NumberOfLogicalProcessors,MaxClockSpeed;"
                            "$os=Get-CimInstance Win32_OperatingSystem|"
                            "Select-Object Caption,Version,BuildNumber,"
                            "OSArchitecture,TotalVisibleMemorySize,"
                            "FreePhysicalMemory;"
                            "$cs=Get-CimInstance Win32_ComputerSystem|"
                            "Select-Object Manufacturer,Model,"
                            "TotalPhysicalMemory;"
                            "$disk=Get-CimInstance Win32_LogicalDisk "
                            "-Filter \"DriveType=3\"|"
                            "Select-Object DeviceID,FileSystem,Size,FreeSpace;"
                            "[pscustomobject]@{cpu=$cpu;os=$os;"
                            "computer=$cs;disks=$disk}|"
                            "ConvertTo-Json -Depth 6 -Compress"
                        ),
                    ],
                    repo=repo,
                    env=env,
                )
            )

    runner_environment = {
        key: os.environ.get(key)
        for key in (
            "RUNNER_OS",
            "RUNNER_ARCH",
            "RUNNER_NAME",
            "RUNNER_ENVIRONMENT",
            "ImageOS",
            "ImageVersion",
            "GITHUB_ACTIONS",
            "GITHUB_REPOSITORY",
            "GITHUB_SHA",
            "GITHUB_REF",
            "GITHUB_EVENT_NAME",
            "GITHUB_RUN_ID",
            "GITHUB_RUN_ATTEMPT",
            "GITHUB_WORKFLOW",
            "GITHUB_JOB",
        )
    }

    return {
        "captured_at_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "platform": {
            "system": platform.system(),
            "release": platform.release(),
            "version": platform.version(),
            "machine": platform.machine(),
            "processor": platform.processor(),
            "python_version": platform.python_version(),
            "python_implementation": platform.python_implementation(),
            "cpu_count": os.cpu_count(),
        },
        "runner_environment": runner_environment,
        "probes": probes,
    }


def release_artifacts(repo: Path) -> list[dict[str, Any]]:
    release_dir = repo / "target" / "release"
    if not release_dir.is_dir():
        return []
    result: list[dict[str, Any]] = []
    for path in sorted(release_dir.iterdir()):
        if not path.is_file():
            continue
        if path.suffix.lower() in {".d", ".rmeta"}:
            continue
        result.append(
            {
                "name": path.name,
                "bytes": path.stat().st_size,
                "sha256": sha256_file(path),
            }
        )
    return result


def summarize_targets(metadata: dict[str, Any]) -> list[dict[str, Any]]:
    targets: list[dict[str, Any]] = []
    for package in metadata.get("packages", []):
        for target in package.get("targets", []):
            targets.append(
                {
                    "package_name": package.get("name"),
                    "package_version": package.get("version"),
                    "target_name": target.get("name"),
                    "target_kind": target.get("kind", []),
                    "crate_types": target.get("crate_types", []),
                    "source_path": target.get("src_path"),
                    "edition": target.get("edition"),
                }
            )
    return targets


def write_step_summary(summary_lines: list[str]) -> None:
    summary_path = os.environ.get("GITHUB_STEP_SUMMARY")
    if not summary_path:
        return
    with open(summary_path, "a", encoding="utf-8", newline="\n") as handle:
        handle.write("\n".join(summary_lines) + "\n")


def self_test() -> int:
    with Path(__file__).open("rb") as handle:
        data = handle.read()
    if not data:
        raise RuntimeError("Audit script is empty.")
    if hashlib.sha256(data).hexdigest() == "0" * 64:
        raise RuntimeError("Impossible SHA-256 self-test result.")
    print("SELF_TEST=PASS")
    return 0


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, default=Path("phase8-source-audit"))
    parser.add_argument("--repository-root", type=Path, default=Path.cwd())
    parser.add_argument("--expected-repository")
    parser.add_argument("--expected-sha")
    parser.add_argument("--runner-label", default="unknown")
    parser.add_argument("--engine", required=False, default="unknown")
    parser.add_argument("--self-test", action="store_true")
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    if args.self_test:
        return self_test()

    repo = args.repository_root.resolve()
    output = args.output.resolve()
    logs_dir = output / "logs"
    output.mkdir(parents=True, exist_ok=True)
    logs_dir.mkdir(parents=True, exist_ok=True)

    env = os.environ.copy()
    env["CARGO_TERM_COLOR"] = "never"
    env["RUST_BACKTRACE"] = "1"

    receipt: dict[str, Any] = {
        "schema": "PHASE8_RUST_NATIVE_THROUGHPUT_SOURCE_AUDIT_RECEIPT_V2",
        "status": "RUNNING",
        "engine": args.engine,
        "runner_label": args.runner_label,
        "expected_repository": args.expected_repository,
        "expected_sha": args.expected_sha,
        "started_at_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "throughput_claim_allowed": False,
        "commands": [],
    }

    failure_path = output / "phase8_source_audit_failure.json"
    receipt_path = output / "phase8_source_audit_receipt.json"

    try:
        if not (repo / ".git").exists():
            raise RuntimeError(f"Not a Git repository: {repo}")
        if not (repo / "Cargo.toml").is_file():
            raise RuntimeError(f"Root Cargo.toml not found: {repo}")

        git_sha = command_text(
            ["git", "rev-parse", "HEAD"], cwd=repo, env=env
        )["output"].strip()
        repository_slug = os.environ.get("GITHUB_REPOSITORY")

        if args.expected_sha and git_sha != args.expected_sha:
            raise RuntimeError(
                f"Git SHA mismatch: expected={args.expected_sha} actual={git_sha}"
            )
        if (
            args.expected_repository
            and repository_slug
            and repository_slug != args.expected_repository
        ):
            raise RuntimeError(
                "Repository mismatch: "
                f"expected={args.expected_repository} actual={repository_slug}"
            )
        if not tracked_worktree_clean(repo):
            raise RuntimeError("Tracked worktree is not clean before audit.")

        receipt["repository"] = repository_slug
        receipt["audited_sha"] = git_sha
        receipt["toolchain"] = {
            "git": command_text(["git", "--version"], cwd=repo, env=env)["output"].strip(),
            "python": sys.version,
            "cargo": command_text(["cargo", "--version"], cwd=repo, env=env)["output"].strip(),
            "rustc": command_text(["rustc", "-Vv"], cwd=repo, env=env)["output"].strip(),
            "rustup": command_text(["rustup", "--version"], cwd=repo, env=env)["output"].strip(),
        }

        hardware = hardware_manifest(repo, env)
        write_json(output / "hardware_manifest.json", hardware)
        receipt["hardware_manifest_sha256"] = sha256_file(
            output / "hardware_manifest.json"
        )

        inventory = inventory_repository(repo)
        write_json(output / "repository_file_inventory.json", inventory)

        engine_terms = {
            "g123": [
                "decode", "restore", "archive", "raw", "lines", "jsonl",
                "csv", "checksum", "sha256", "fixture", "benchmark",
            ],
            "v07": [
                "decode", "restore", "archive", "sidecar", "permutation",
                "unrank", "canonical", "fingerprint", "graph",
                "reachability", "csv", "fixture", "benchmark",
            ],
        }
        source_map = rust_source_map(repo, engine_terms.get(args.engine, []))
        write_json(output / "rust_source_map.json", source_map)

        fixtures = fixture_inventory(repo)
        write_json(output / "fixture_inventory.json", fixtures)

        workflows = workflow_inventory(repo)
        write_json(output / "workflow_inventory.json", workflows)

        commands = [
            (
                "cargo_metadata",
                [
                    "cargo", "metadata", "--format-version", "1",
                    "--no-deps", "--locked", "--manifest-path", str(repo / "Cargo.toml"),
                ],
            ),
            (
                "cargo_tree",
                [
                    "cargo", "tree", "--workspace", "--locked",
                    "--edges", "normal,build,dev",
                ],
            ),
            ("cargo_fmt_check", ["cargo", "fmt", "--all", "--", "--check"]),
            (
                "cargo_check_all_targets",
                ["cargo", "check", "--workspace", "--all-targets", "--locked"],
            ),
            (
                "cargo_clippy_all_targets",
                [
                    "cargo", "clippy", "--workspace", "--all-targets", "--locked",
                    "--", "-D", "warnings",
                ],
            ),
            (
                "cargo_test_release_all_targets",
                [
                    "cargo", "test", "--workspace", "--all-targets",
                    "--release", "--locked", "--", "--nocapture",
                ],
            ),
            (
                "cargo_build_release",
                ["cargo", "build", "--workspace", "--release", "--locked"],
            ),
        ]

        for name, argv in commands:
            receipt["commands"].append(
                run_command(
                    name=name,
                    args=argv,
                    cwd=repo,
                    logs_dir=logs_dir,
                    env=env,
                )
            )

        metadata_log = logs_dir / "cargo_metadata.log"
        metadata_text = metadata_log.read_text(encoding="utf-8")
        metadata = None
        for candidate in reversed(metadata_text.splitlines()):
            candidate = candidate.strip()
            if not candidate.startswith("{"):
                continue
            try:
                metadata = json.loads(candidate)
                break
            except json.JSONDecodeError:
                continue
        if metadata is None:
            raise RuntimeError(
                f"Could not parse Cargo metadata JSON from {metadata_log}"
            )
        targets = summarize_targets(metadata)
        write_json(output / "cargo_target_summary.json", targets)

        receipt["counts"] = {
            "repository_files": len(inventory),
            "rust_files": source_map["rust_file_count"],
            "public_symbols": len(source_map["public_symbols"]),
            "test_symbols": len(source_map["test_symbols"]),
            "keyword_matches": len(source_map["keyword_matches"]),
            "fixtures": len(fixtures),
            "workflows": len(workflows),
            "packages": len(metadata.get("packages", [])),
            "targets": len(targets),
            "benchmark_targets": sum(
                1 for target in targets if "bench" in target["target_kind"]
            ),
            "binary_targets": sum(
                1 for target in targets if "bin" in target["target_kind"]
            ),
            "test_targets": sum(
                1 for target in targets if "test" in target["target_kind"]
            ),
        }
        receipt["release_artifacts"] = release_artifacts(repo)

        if not tracked_worktree_clean(repo):
            raise RuntimeError("Tracked worktree changed during audit.")

        receipt["status"] = "PASS"
        receipt["completed_at_utc"] = time.strftime(
            "%Y-%m-%dT%H:%M:%SZ", time.gmtime()
        )
        receipt["guarantees"] = [
            "The exact checked-out Git SHA was audited.",
            "No tracked repository file changed.",
            "Rust format, check, clippy, release tests, and release build passed.",
            "Cargo targets, Rust source APIs, fixtures, workflows, and release artifacts were inventoried.",
            "Command wall times are build diagnostics, not throughput claims.",
        ]
        receipt["next_action"] = (
            "Build the Phase 8 Rust throughput harness from these audited APIs."
        )
        write_json(receipt_path, receipt)

        summary_lines = [
            f"# Phase 8 source audit — {args.engine} / {args.runner_label}",
            "",
            f"- Status: **PASS**",
            f"- SHA: `{git_sha}`",
            f"- Rust files: `{receipt['counts']['rust_files']}`",
            f"- Public symbols: `{receipt['counts']['public_symbols']}`",
            f"- Fixtures: `{receipt['counts']['fixtures']}`",
            f"- Benchmark targets found: `{receipt['counts']['benchmark_targets']}`",
            "- Throughput claim produced: **No**",
        ]
        write_step_summary(summary_lines)

        print("STATUS=PASS")
        print(f"ENGINE={args.engine}")
        print(f"RUNNER_LABEL={args.runner_label}")
        print(f"AUDITED_SHA={git_sha}")
        print(f"RECEIPT={receipt_path}")
        print(f"RECEIPT_SHA256={sha256_file(receipt_path)}")
        print("FINAL_MARKER=PASS_PHASE8_GITHUB_SOURCE_AUDIT_V01")
        return 0

    except Exception as exc:
        receipt["status"] = "FAIL"
        receipt["completed_at_utc"] = time.strftime(
            "%Y-%m-%dT%H:%M:%SZ", time.gmtime()
        )
        receipt["error"] = {
            "type": type(exc).__name__,
            "message": str(exc),
            "traceback": traceback.format_exc(),
        }
        write_json(failure_path, receipt)
        write_step_summary(
            [
                f"# Phase 8 source audit — {args.engine} / {args.runner_label}",
                "",
                "- Status: **FAIL**",
                f"- Error: `{type(exc).__name__}: {exc}`",
                f"- Failure receipt: `{failure_path}`",
            ]
        )
        print(f"STATUS=FAIL ERROR={type(exc).__name__}: {exc}", file=sys.stderr)
        print(f"FAILURE_RECEIPT={failure_path}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
