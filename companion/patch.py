"""Patch the pinned, separately licensed Free Game Claimer checkout for RustyLoot."""
from pathlib import Path
import shutil, sys
repo = Path(sys.argv[1])
project = repo / "wxt-dev-wxt"
here = Path(__file__).resolve().parent
def replace(path, old, new):
    source = path.read_text(encoding="utf-8")
    if old not in source:
        raise RuntimeError(f"Upstream changed: {path}: {old[:100]}")
    path.write_text(source.replace(old, new, 1), encoding="utf-8")
shutil.copyfile(here/"rustylootBridge.ts", project/"entrypoints/utils/rustylootBridge.ts")
background = project/"entrypoints/background.ts"
replace(background, 'import {MessageRequest}', 'import {startRustyLootBridge} from "@/entrypoints/utils/rustylootBridge.ts";\nimport {MessageRequest}')
replace(background, '    this.watchErrors();', '''    this.watchErrors();
    startRustyLootBridge(() => this.unlessRunning(() => this.getFreeGamesList(true, undefined, "Claim now")), (pick) => this.claimPickedGame(pick));''')
replace(background, 'this.getSteamGamesList(claimSteam && await shouldClaim(), force), STEAM_GAMES_URL',
        'this.getSteamGamesList(false, force)')
replace(background, 'const spinWheel = claimIndieGala &&', 'const spinWheel = false && claimIndieGala &&')
replace(background, '  async claimPick(pick: GamePick) {', '''  async claimPick(pick: GamePick) {
    // Steam account interactions remain manual. No automated Steam checkout.
    if (pick.platform === Platforms.Steam) {
      if (pick.link.startsWith("https://store.steampowered.com/")) await browser.tabs.create({url:pick.link,active:true});
      return;
    }''')
# Extra guard for any other path that sends the common automated claim routine.
replace(background, '    if (games.length === 0) return;', '    games = games.filter(game => game.platform !== Platforms.Steam);\n    if (games.length === 0) return;')
# Don't direct a companion user to the upstream welcome/feedback site.
s=background.read_text(encoding="utf-8")
s=s.replace('await setUninstallPage();','await browser.runtime.setUninstallURL("");')
s=s.replace('await browser.tabs.create({ url: withSiteLanguage(WELCOME_URL), active: true });','await browser.tabs.create({ url: browser.runtime.getURL("/popup.html"), active: true });')
background.write_text(s, encoding="utf-8")
# Only zero-price rows explicitly showing the full discount. Do not treat missing
# price information as a free game. This also excludes regular sale games.
steam=project/"entrypoints/utils/steamGames.ts"
replace(steam, 'if (href && title && !isPricedSearchRow(node)) {',
        'if (href && title && searchRowPrice(node) === 0 && node.querySelector(".discount_pct")?.text?.trim() === "-100%" && !/free weekend|free trial|demo/i.test(title)) {')
config=project/"wxt.config.ts"
replace(config, 'permissions: [\'storage\',', 'permissions: [\'nativeMessaging\', \'storage\',')
# Missing preference is always list-only, even before onInstalled runs.
replace(project/"entrypoints/utils/listOnly.ts", 'return value === true;', 'return value !== false;')
replace(background, '    } else if (r.reason === "install") {', '    } else if (r.reason === "install") {\n      await setStorageItem("listOnly", true);\n      await setStorageItem("claimFrequency", "hourly");')
# The modified extension is distinctly named and has its own install identity.
(project/"RUSTYLOOT-NOTICE.md").write_text(
    "RustyLoot Companion is a modified GPL-3.0 build of Free Game Claimer by Svit Spindler (spin311). "
    "Original source: https://github.com/spin311/epic-free-games-claim\n"
    "Added native snapshot synchronization, default list-only mode, and manual-only Steam claims.\n",encoding="utf-8")
