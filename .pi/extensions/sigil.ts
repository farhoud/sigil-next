import { existsSync, readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const extensionDir = dirname(fileURLToPath(import.meta.url));
const packageRoot = resolve(extensionDir, "../..");
const skillsDir = resolve(packageRoot, "skills");
const rulePath = resolve(packageRoot, "rules/AGENTS.md");

export default function sigilPiExtension(pi: any) {
  pi.on("resources_discover", async () => ({ skillPaths: [skillsDir] }));

  pi.on("before_agent_start", async (event: any, ctx: any) => {
    const cwd = ctx?.cwd;
    if (!cwd || !existsSync(join(cwd, ".sigil", "config.json"))) {
      return undefined;
    }
    if (!existsSync(rulePath)) {
      return undefined;
    }
    const rule = readFileSync(rulePath, "utf8").trim();
    if (!rule) {
      return undefined;
    }
    return {
      systemPrompt: `${event.systemPrompt}\n\n${rule}`,
    };
  });
}
