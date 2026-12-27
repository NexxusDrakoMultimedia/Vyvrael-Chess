# The Vyvræl website

The source of <https://vyvrael.nexxusdrako.au/>: a home page, a results page
and a 404 page. `build.py` (Python 3, standard library only) writes them from
the result files of this repository to `website/dist/`, which is not
committed. Cloudflare serves that folder as an assets-only Worker: there is
no Worker script, and the pages have no JavaScript of their own. Cloudflare
adds two scripts to them, see "Cloudflare's two scripts" below.

## Where the numbers come from

| On the site | Source | How |
| --- | --- | --- |
| Version and date | the newest dated section of `CHANGELOG.md` | parsed |
| Ladder table and chart | `docs/testing/ladder-Baseline-4-ratings.csv` | parsed, and its totals checked |
| Release against release | `docs/testing/results-0.6.0.md`, `results-0.4.0.md`, `results-0.3.0.md` | parsed, and the score checked |
| SPRTs | `docs/testing/sprt-history.md`, up to the run `last_run` in `data/site.json` | parsed, and the score checked |
| The newest release's place, conditions, GUIs, processors, the bot's version | `data/site.json` | each value names its source and quotes it, and the quote must still be there |
| The three statements | `data/statements.json` | tested against `README.md` |

A missing file, a changed column, a wrong row count, a value that does not
parse or a quote that is gone stops the build with a message, and
`website/dist/` stays as it was. So does a new release in `CHANGELOG.md`
until somebody has checked the site's words against it and changed
`written_for_release` in `data/site.json`. An SPRT that was not accepted
must be listed under `shown` there, or the build fails.

`make_images.py` makes the avatar, the icons and the share image. It needs
Pillow and is run by hand, only when the artwork changes.

## Build and look at it

From the repository's root (`python3` on Linux):

```powershell
python website/build.py
```

Then, in `website/`, with Node.js 22.19 or later:

```powershell
npx wrangler@4.177.0 dev
```

It prints a local address, normally <http://localhost:8787/>. The tests run
with the other script tests; for these alone:

```powershell
python -m unittest discover -s scripts/tests -p "test_website*.py"
```

## First deploy (the maintainer)

Done on 2026-12-23; kept for a new start. Since then a push to `main`
deploys the site, see "Workers Builds" below. Agents never log in to
Cloudflare, run a deploy by hand or change DNS.

1. In the Cloudflare dashboard, open `nexxusdrako.au`, then **DNS**, then
   **Records**, and look for a record named `vyvrael`. If there is one, stop
   and find out what uses it: Wrangler can replace an existing record when it
   sets up a Custom Domain.
2. Build, from the repository's root: `python website/build.py`
3. In `website/`, check what would be sent:
   `npx wrangler@4.177.0 deploy --dry-run`
4. `npx wrangler@4.177.0 login`, and approve it in the browser.
5. `npx wrangler@4.177.0 deploy`

The deploy makes the Worker `vyvrael-chess`, the DNS record and the
certificate. The certificate can take a few minutes. The host name then also
appears in the public certificate logs, as every HTTPS name does.

## Check that it worked

```powershell
curl.exe -sI https://vyvrael.nexxusdrako.au/
```

```powershell
curl.exe -sI https://vyvrael.nexxusdrako.au/no-such-page
```

The first must say `200` and show `content-security-policy`; the second must
say `404`. Then open both pages and compare the version and the ladder's
first and last rows with their sources.

## Cloudflare's two scripts

The Content-Security-Policy, written by `headers()` in `seo.py`, allows two
scripts that Cloudflare adds to the pages (the maintainer's decision,
2026-12-23):

| Script | What it does | What allows it |
| --- | --- | --- |
| [Web Analytics](https://developers.cloudflare.com/web-analytics/faq/) beacon | measures page loads; sets no cookie | its host in `script-src`; `connect-src 'self'` for `/cdn-cgi/rum` |
| [JavaScript Detections](https://developers.cloudflare.com/cloudflare-challenges/challenge-types/javascript-detections/), inline | looks for bots; can set the cookie `cf_clearance` | the nonce in `script-src`, which Cloudflare copies onto the script; `'self'` for `/cdn-cgi/challenge-platform/` |

The nonce is the same for every request, because no code runs that could
change it. It is narrower than `'unsafe-inline'`, but it is not a secret.

The policy still blocks scripts from other hosts and inline scripts without
the nonce. It does not block a Cloudflare feature whose script comes from
this host name, under `/cdn-cgi/`. Turn off features the site does not need
(Rocket Loader, e-mail obfuscation) for this host name instead of loosening
the policy further.

## Later deploys and going back

Every push to `main` deploys the site, see "Workers Builds" below; when to
push for a release is in [`docs/RELEASING.md`](../docs/RELEASING.md). By hand,
the steps are 2, 3 and 5 above. To go back to the version before, in
`website/`:

```powershell
npx wrangler@4.177.0 rollback
```

It asks before it changes anything. `npx wrangler@4.177.0 deployments list`
shows what is there.

## After the launch (the maintainer)

- [ ] Google Search Console: add the property, submit
      `https://vyvrael.nexxusdrako.au/sitemap.xml`, inspect both pages.
- [ ] Bing Webmaster Tools: the same (it can import from Search Console).
- [ ] Link to the site from nexxusdrako.au, the GitHub repository's website
      field, `README.md` and the Lichess bot's profile.
- [ ] Look at a shared link in one app that shows previews.

## Workers Builds

Cloudflare builds and deploys the site on every push to `main` (the
maintainer, 2026-12-27). It is set up in the dashboard; these are the
settings planned for it:

| Setting | Value |
| --- | --- |
| Project name | `vyvrael-chess`, the `name` in `wrangler.jsonc`: they must match |
| Root directory | `website` |
| Preview builds | off |
| Build command | `python3 build.py` |
| Deploy command | `npx wrangler@4.177.0 deploy` |
| Watch paths, include | `website/*`, `branding/*`, `docs/*`, `CHANGELOG.md`, `README.md` |

The catch: a push to `main` publishes the site, so run
`python website/build.py --check` and look at the pages under `wrangler dev`
before pushing.

## Licences

The code is GPL-3.0-or-later, like the engine. Not under the GPL: everything
from [`branding/`](../branding/README.md) (all rights reserved), the fonts
(SIL Open Font Licence, beside them in `static/fonts/`), the two flags and
the 0RWX badge. See "The website" in
[`docs/DEPENDENCIES.md`](../docs/DEPENDENCIES.md).

## Not in this version

Ideas only: a page for each release, the older ladders, the full SPRT
history, a live Lichess feed, annotated games, and playing the engine in the
browser.
