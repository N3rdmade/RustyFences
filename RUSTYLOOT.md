# RustyLoot preview

Create a fence using the existing **New fence** menu and select **RustyLoot · Free games**.

- Current lists active games from Epic's public promotion feed and GamerPower's public game giveaway feed.
- Upcoming lists announced Epic promotions; it cannot predict unannounced games or schedules from every store.
- History records games explicitly marked claimed by the user; Undo removes a record.
- Open hands the official store or recognized giveaway listing to your default browser. It does not issue orders, add games to an account or verify ownership.
- The fence refreshes every 30 minutes while active. Failed feeds are retried after five minutes, preserving the last successful results in memory. No passwords, sessions, browser cookies, checkout requests, PowerShell, browser automation, or new runtime dependencies.
- Prime offers may require an active membership. Dates and retail prices are feed metadata, not guarantees. Verify the giveaway and price on the store.
- Claim history is stored with the fence's layout and included in layout backup/export. Different fences have separate histories.
- The list is not exhaustive. The aggregator can misclassify offers; the parser filters explicitly marked non-game offers and obvious trial titles.

## Sources and next steps
Giveaway data: [GamerPower](https://www.gamerpower.net/) and Epic's public free-game promotions feed. Free Game Claimer ([spin311](https://github.com/spin311/epic-free-games-claim), GPL-3.0) was reviewed for architectural reference only. RustyLoot uses independently written Rust code and does not bundle the extension or its automation.

The extension uses browser sessions and store tabs; native unattended claiming is not implemented. Future storefront integrations need explicit user consent, authorized claim mechanisms, exact zero-total validation, reliable ownership confirmation, and a manual fallback when login/MFA or CAPTCHA is required. Steam automated claiming is not planned without permission. Never mark a claim automatically without positive confirmation.

This feature branch produces a Windows build artifact without publishing a stable updater manifest. Before release, test real feeds on Windows, narrow/docked fence layout, scrolling, backups, store links and Windows Defender behavior. Game artwork and account linking are deferred.
