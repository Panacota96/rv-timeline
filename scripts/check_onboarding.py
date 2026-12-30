"""Check the developer reading path without running commands from Markdown."""
from pathlib import Path
import re
import sys


def check(root):
    errors = []

    def read(path):
        return (root / path).read_text(encoding="utf-8")

    def require(path, target):
        if not re.search(r"\]\(" + re.escape(target) + r"(?:#[^)]*)?\)", read(path)):
            errors.append(f"{path}: missing link to {target}")

    for page in ("installation", "architecture", "development", "theory"):
        require("README.md", f"docs/{page}.md")
        if not (root / f"docs/{page}.md").is_file():
            errors.append(f"docs/{page}.md: missing page")
    require("CONTRIBUTING.md", "docs/development.md")
    require("docs/development.md", "../CONTRIBUTING.md")
    require("docs/development.md", "architecture.md#developer-walkthrough")
    section = read("docs/architecture.md").partition("## Developer walkthrough\n")[2]
    section = section.split("\n## ", 1)[0]
    if "](theory.md#" not in section:
        errors.append("docs/architecture.md: link the walkthrough to a theory section")
    for label, page in (("walkthrough", section), ("CONTRIBUTING.md", read("CONTRIBUTING.md"))):
        sources = re.findall(r"\]\((?:\.\./)?(src/[^)#]+)", page)
        if not sources:
            errors.append(f"{label}: missing Rust source link")
        for path in sources:
            if ".." in Path(path).parts or not (root / path).is_file():
                errors.append(f"{label}: broken source link to {path}")
    package = re.search(r'^name\s*=\s*"([^"]+)"', read("src/core/Cargo.toml"), re.M)
    command = re.search(r"^cargo test --locked -p ([\w-]+) --lib (\w+)$", section, re.M)
    if not command or not package or command[1] != package[1]:
        errors.append("docs/architecture.md: expected a locked core library test command")
    else:
        definition = re.compile(r"\bfn\s+" + re.escape(command[2]) + r"\s*\(")
        if not any(definition.search(p.read_text(encoding="utf-8"))
                   for p in (root / "src/core/src").rglob("*.rs")):
            errors.append(f"Missing walkthrough function: {command[2]}")
    return errors


if __name__ == "__main__":
    problems = check(Path(__file__).resolve().parents[1])
    for problem in problems:
        print(problem, file=sys.stderr)
    sys.exit(bool(problems))
