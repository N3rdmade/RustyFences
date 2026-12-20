// RustyLoot companion integration, GPL-3.0, derived companion built separately
// from spin311/epic-free-games-claim. Do not transfer cookies, codes or passwords.
import { browser } from 'wxt/browser';
import { getStorageItem } from "@/entrypoints/hooks/useStorage.ts";
import { readListedGames } from "@/entrypoints/utils/confirmedClaims.ts";
import { readClaimHistory } from "@/entrypoints/utils/claimHistory.ts";
import type { FreeGame } from "@/entrypoints/types/freeGame.ts";

const ALARM = "rustylootNativeSync";
const HOST = "local.rustyfences.loot";
let sending = false;
const platform = (s: string) => s === "Epic Games" ? "Epic" : s;
const normalize = (g: Partial<FreeGame>, upcoming = false) => ({
    id: `${platform(g.platform ?? "")}|${g.link ?? ""}|${g.title ?? ""}`,
    platform: platform(g.platform ?? ""), title: (g.title ?? "").slice(0,180),
    url: g.link ?? "", image: g.img ?? "", worth: "",
    starts: g.startDate ?? "", ends: g.endDate ?? "",
    upcoming: upcoming || g.future === true, membership: g.platform === "Prime Gaming",
    owned: g.claimed === true
});
async function sync(onCheck: () => Promise<void>, onPick: (pick: unknown) => Promise<void>) {
    if (sending) return;
    sending = true;
    try {
        const now = Date.now();
        const current = await readListedGames();
        const future = await getStorageItem<FreeGame[]>("futureGames") ?? [];
        const games = [...current.filter(g => !g.unavailable && !g.mobilePlatform && !/free weekend|free trial| demo|dlc|beta access/i.test(g.title) &&
            (!g.endDate || Date.parse(g.endDate) > now)).map(g => normalize(g)),
            ...future.filter(g => !g.mobilePlatform && (!g.startDate || Date.parse(g.startDate) > now))
                .map(g => normalize(g,true))].slice(0,250);
        const claims = readClaimHistory(await getStorageItem("claimHistory")).slice(0,2000)
            .map(c => ({ offer: normalize({...c, claimed:true}), recorded_at:c.claimedAt, confirmed:true }));
        const reply: unknown = await browser.runtime.sendNativeMessage(HOST, {
            updated: new Date().toISOString(), checked: (await getStorageItem<string>("lastCheckAt")) ?? "",
            busy: (await getStorageItem<boolean>("isClaiming")) === true,
            auto_claim: (await getStorageItem<boolean>("listOnly")) === false,
            games, claims
        });
        if (reply && typeof reply === "object" && "check" in reply && reply.check === true) {
            // The native fence can only request a check. Existing opt-in/list-only and store
            // permission settings remain authoritative, including the zero-total checks.
            await onCheck();
        } else if (reply && typeof reply === "object" && "pick" in reply && reply.pick) {
            await onPick(reply.pick);
        }
    } catch {
        // Native host isn't yet installed or the user is on a different device.
        // Local browser operation continues; no popup or retry storm.
    } finally { sending = false; }
}
export function startRustyLootBridge(onCheck: () => Promise<void>, onPick: (pick: unknown) => Promise<void>) {
    browser.alarms.onAlarm.addListener(alarm => {
        if (alarm.name === ALARM) void sync(onCheck, onPick);
    });
    browser.storage.onChanged.addListener((changes, area) => {
        if (area === "local" && (changes.claimHistory || changes.isClaiming?.newValue === false ||
            changes.listOnly || changes.lastCheckAt)) void sync(onCheck, onPick);
    });
    void browser.alarms.create(ALARM, { periodInMinutes: 1 });
    void sync(onCheck, onPick);
}
