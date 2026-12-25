// Inventory of declared licenses, including build tools and platform variants.
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";

const lock = JSON.parse(readFileSync("package-lock.json", "utf8"));
const cargo = JSON.parse(
  execFileSync(
    "cargo",
    ["metadata", "--locked", "--format-version", "1", "--manifest-path", "src-tauri/Cargo.toml"],
    { encoding: "utf8", maxBuffer: 32 * 1024 * 1024 },
  ),
);

const inventory = [
  ...Object.entries(lock.packages)
    .filter(([path]) => path)
    .map(([path, pkg]) => [
      "npm",
      pkg.name ?? path.split("node_modules/").at(-1),
      pkg.version,
      pkg.license,
    ]),
  ...cargo.packages
    .filter((pkg) => !cargo.workspace_members.includes(pkg.id))
    .map((pkg) => ["cargo", pkg.name, pkg.version, pkg.license]),
];

console.log("registry\tpackage\tversion\tdeclared_license");
for (const [source, name, version, license] of inventory) {
  console.log([source, name, version, license ?? "REVIEW"].join("\t"));
  if (!license) process.exitCode = 1;
}
