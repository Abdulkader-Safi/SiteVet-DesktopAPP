# Releases

## v2.0.0 (2026-12-29)

A new design for the whole app and for the HTML report.

- Overview is a new tab. It lists what to fix first, the score with what is behind it, every category, and the AI agent checklist.
- Issues and Pages keep the list on the left and the details on the right. Both have a search and a category filter.
- Every page has three tabs: what to fix, its measurements, and the checks it passed.
- Changes groups what is new and what is fixed by issue. History has a new score chart, and you can pick any two runs to compare.
- A running audit shows four steps, the finished pages with their counts, and an activity log you can copy. When it ends you choose when to open the report.
- Several sites have one screen: the ones that need you first, then running, waiting and done.
- The HTML report has the new design, light and dark. It is still one file that works offline and prints to PDF.
- Keyboard: P searches sites, / searches the list, C opens the categories, Esc closes. Every button shows a ring when it has focus.
- An address with a user name or password in it is refused, because addresses are saved in history and reports.
- Your history and saved defaults carry over.

## v1.2.0 (2026-12-29)

Choose which categories an audit runs. Audits now run on sitevet 0.10.0, which checks whether AI agents can use a site.

- The new audit form and Settings list every category by name. Pick the ones you want, or none to run everything. This replaces the "Only categories" and "Skip categories" text fields. "Pick for AI search" selects eight categories in one click.
- Picking Accessibility turns on rendered checks, unless you have a PageSpeed key. Without either it ran no checks and scored 100.
- New category, Agentic browsing. It warns about a broken `llms.txt`, a broken Agentic Resource Discovery file, and forms marked up for agents that they can't use. A site with none of these loses no points.
- The Site-wide tab shows the agent checklist and other measurements across the site, such as the link graph and click depth.
- A run is compared with the last run of the same categories. History names the categories a partial run covered, leaves it off the overall line, and says so when you compare two runs that covered different ones.
- "Run audit again" in History repeats the categories of the latest run. Everything else comes from your defaults.
- Site-wide problems now count in a site's issue total.
- Saved defaults with a misspelled category still work: the unknown name is dropped. A saved skip list becomes the matching picks.
- Your score can move on the first audit after this update, because of the new category.

## v1.1.0 (2026-12-27)

Audits now run on sitevet 0.8.1.

- Fixed: the contact details check said "no address" when the address was the text of a Google Maps link. A Maps link with a number in its text now counts as an address (issue #11).
- With rendered checks on, a page that fails to render in Chrome is tried once more at the end. If it fails again, you get one accessibility warning with the reason. The speed checks say "Not measured" and no longer lower the score.
- Your score can move on the first audit after this update. History and Changes show a note when two runs used different sitevet versions.

## v1.0.2 (2026-12-27)

Copy findings out of a report.

- The text on a finding can be selected and copied: title, rule name, message, evidence and fix (issue #12).
- Copy, at the top right of each finding, puts all of it on the clipboard with the page URL, ready for a ticket or a chat.

## v1.0.1 (2026-12-27)

The Pages tab now shows every issue it counts.

- Fixed: a category could count a warning and list no page for it, because the warning came from a site-wide check. Pick a category and its site-wide findings are now the first row.
- Fixed: failures were hard to find in a category. Pages that fail in it now come first, then pages with warnings, and each page's label counts that category only.
- On a page, failures are listed first, then warnings, then info.

## v1.0.0 (2026-12-27)

Audits now run on sitevet 0.8.0, which raises fewer false alarms.

- A noindex page past the start page, a missing Organization schema on inner pages, and external sites that refuse the request (401, 403, 429) are now info, so they no longer lower the score.
- Duplicate checks skip noindex pages and pages whose canonical points elsewhere. Pages of a paginated series can share a title and description.
- There are 104 checks instead of 105: two of them reported the same noindex tag.
- History and Changes show a note when the two runs used different sitevet versions, since some fixed or new issues may come from the updated checks. Your score can move on the first audit after this update for the same reason.
- Security: `serde_json` is updated for RUSTSEC-2026-0649, RUSTSEC-2026-0650 and RUSTSEC-2026-0659.

## v0.5.0 (2026-11-24)

- Windows: the SiteVet icon now shows on the window, the taskbar, the Start menu and the desktop shortcut. Before, Windows showed its generic icon, because the icon was never built into the .exe (issue #8).

## v0.4.0 (2026-11-24)

See what an audit is doing while it runs, and delete runs you no longer need.

- The running screen names the stage it is in: crawling, rendering pages in Chrome with a count, or checking. Before, an audit with rendered checks on sat on "Crawling pages" for minutes while Chrome worked.
- A line under the progress bar shows how long ago the audit last reported. After 30 quiet seconds it turns amber and says what is in progress.
- An activity log next to the page list records every step with its time. Copy it for a bug report.
- Delete a whole site from the sidebar, or one run from the History tab. A confirm dialog comes first, since the sitevet CLI reads the same history.

## v0.3.0 (2026-11-24)

Settings and export, with fixes from a code review. v0.2.0 was never published; its changes ship here.

- Settings, behind the gear in the top bar, shows the app version and links to GitHub, the sitevet crate and abdulkadersafi.com. It also holds your audit defaults, every option the new audit form has. New audits start from them, and a value changed on the new audit form applies to that audit only.
- Export saves the open run as an HTML report, Markdown or JSON. Choose where in the save dialog, then open the file or show it in Finder from the card that appears.
- When a newer release is out, the app offers it in a card in the bottom-right corner.
- Fixed: cancelling a site in a batch no longer stalls the sites queued after it, and a second batch no longer strands the first one's queue.
- Fixed: runs on http and https versions of a site, or typed with capitals, are matched to the right site, so run numbers and "Open report" are correct.

## v0.1.0 (2026-11-24)

First release. Audit one site or a list of sites, watch pages finish as they are checked, and read each report page by page. History charts the score across runs and compares any two of them. Dark and light themes. Runs are stored in the same history database as the `sitevet` CLI.
