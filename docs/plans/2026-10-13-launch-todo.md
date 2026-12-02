# Launch to-do list

Written 2026-10-13. Nothing here is started unless it is ticked. The owner wants to come back to
all of these at the end.

**2026-12-02: the app is free and 1.0.0 is released from the website.** Every item about Polar,
payouts, licence keys, refunds, disputes, the free allowance and the paid release no longer applies.

**Money needed:** about $110 a year. Apple is $99; a domain is $10 to $14. Everything else has a
free route.

## 1. Only you can do these (accounts and money)

- [ ] Buy the domain, before the site goes live. Cloudflare sells at cost: `.com` about $10.44 a
      year, `.app` $14.20. If you are a student, GitHub's Student Developer Pack gives one free
      for a year.
- [ ] Create a free Cloudflare account. It will host the site and forward the support email.
- [ ] Make a support address. A free Gmail address works today; `support@yourdomain` can forward
      to it once the domain exists.
- [ ] Finish Polar's identity check, then set up the payout.
- [ ] Join the Apple Developer Program ($99 a year) just before you start charging.

## 2. Decisions I need from you

- [ ] Refund window. DaisyDisk gives 30 days; Mole and StorageRadar give 14. I suggest 14.
- [ ] How many Macs one license covers. Polar is set to 5, the same as DaisyDisk.
- [ ] Free version: open every suggestion list and limit only removal? I recommend yes.
- [ ] Intel Macs: support them or not. The build already includes Intel; the site says Apple
      Silicon only. One of the two has to change.
- [ ] Whether the code repository stays private. It decides where the downloads are hosted.

## 3. I do these once the items above are done

- [ ] Move the site from Vercel to Cloudflare Pages. Vercel's free plan forbids a site that sells.
      Needs: your Cloudflare account.
- [ ] Write the refund, terms, privacy and contact pages. Needs: the refund window and the email.
- [ ] Build the activation Worker on Cloudflare (decided 2026-11-01). It holds the production
      private license key, checks the buyer's `SJ` key with Polar and returns a signed license, so
      the app stays offline after activation. Polar's keys can't pass the app's signature check by
      themselves. Needs: your Cloudflare account and Polar approved.
- [ ] Wire Polar into the app and the site: the buy button, `exchange_key` calling the Worker, and
      the production public key in place of the development one. Then correct "no network except
      update checks" in `PRODUCT.md`, and the privacy page: activation makes one network call.
- [ ] Add notarization to the release workflow. Needs: your Apple account.
- [x] Make the downloads and the update feed public: served from the website since 1.0.0 (2026-12-02).

## 4. At go-live, in this order

- [ ] Change the site's address to the domain (`BASE` in `scripts/build_website.py`) and rebuild.
- [x] (Done 2026-12-02.) The new site went live on 2026-11-01 with "Coming soon" in place of every Download
      button, and no way to buy. Publish the release, then point `get_button` in
      `scripts/build_website.py` at the download, restore `downloadUrl` and `offers`, remove the
      "Coming soon" lines, and deploy. Never the other way round.
- [ ] Run `./scripts/indexnow.sh` so Bing re-reads the pages.
- [ ] You: add the site in Google Search Console and Bing Webmaster Tools and submit `sitemap.xml`.
- [ ] Post in the free places: Reddit's Mac communities, Product Hunt, AlternativeTo.

## Search and AI answers: what needs you (the rest was done 2026-11-01)

The site already passes the checks; what is left needs an account, a name or real people.

- [ ] When the domain is bought: change `BASE`, rebuild, and 301 every old `vercel.app` address to
      the same path on the domain. Don't delete the Vercel project until the new addresses are indexed.
- [ ] Add the site to Google Search Console and Bing Webmaster Tools, submit `sitemap.xml`, and use
      Search Console's removal tool for the old rules page if it was indexed.
- [ ] Decide who the site says wrote it. Articles currently name only the product. A real name with a
      short bio and links (`Person` in the page data) is the biggest trust gap left.
- [ ] Add a support address and the privacy, terms and refund pages. Search and AI systems both look
      for these on a site that sells something.
- [ ] Be findable elsewhere: YouTube demo, honest Reddit posts (say you made it), AlternativeTo, and
      profiles to link from the page data. AI answers lean on these more than on the site itself.
- [ ] Rerun the Lighthouse and link checks after the move, and ask real buyers about the guides.

## 5. Product work that does not block the launch

- [ ] Scan three to five Macs that belong to non-developers. Write down the "safe to delete"
      figure and what the suggestions find. This is the biggest unknown in the product.
- [ ] Add a duplicate finder. It is the main feature rivals have and we don't.
- [ ] Write guides on iPhone backups, Messages and Photos, the things that fill an ordinary Mac.
- [ ] Keep the free-allowance note in the Keychain as well, once the app is signed.
- [ ] Refresh `.impeccable/design.json`; it still describes the old website.

## 6. Loose ends from the 2026-10-13 session

- [ ] Not yet verified: the Firefox cache steps (Mozilla's page blocked the check), the wording of
      the seven older pages, real Safari and a real phone, and Google's rich-results test (needs
      the live site).
- [ ] Not yet tested in the running app: permanent delete, uninstalling an app with its data, the
      Spotlight fix, license activation, the low-disk warning, Full Disk Access, What grew, and the
      free-allowance note.
- [ ] Yours to veto: `robots.txt` allows AI training crawlers; the About page and the developer
      guide publish the 127 GB and 66 GB origin story; About says "made by one developer" with no
      name.
- [ ] `~/Library/Logs/Homebrew` is still in the Trash from the removal test on 10 October. Drag it
      back if you want it.

## 7. Fixed into the app at release: get these right before the first paid build

A copy that has shipped cannot be corrected except by an update, and it finds updates through the
address it shipped with.

- [ ] Decide where updates live. The app looks for them at
      `github.com/IMPrimph/storage-janitor/releases/...`, which is private and returns 404. A copy
      shipped with a dead address can never update itself.
- [ ] Make a new update signing key before the paid release, and keep it in two places (a password
      manager and the GitHub secret). The old `storage-janitor-updater.key` is lost (owner, 14 Oct);
      its only copy is probably the GitHub secret, which can't be read back. Cost of the switch: the
      copies of v0.1.0 already installed won't update themselves. GitHub counts 3 downloads of that
      installer since June, so at most a few people download once by hand.
- [ ] The development license key is lost too. Nothing to recover: the production key replaces it
      before the paid release anyway. Keep the production one in two places from day one.
- [ ] Point the in-app "Get the full version" link at the final address. It is
      `storage-janitor.vercel.app/pricing/` in `src-tauri/src/commands.rs`.
- [ ] Set the oldest macOS it supports. None is set, and it has only been run on macOS 27. Test on
      the oldest one chosen and say it on the site.
- [ ] Raise the version from 0.1.0 (for example to 1.0.0) with `./scripts/release.sh`.

## 8. Test with real people before charging

The app deletes files. A data-loss bug after launch is the worst thing that can happen to it.

- [ ] Private beta: five to ten people run it on their own Macs, developers and non-developers.
- [ ] Clean-install run of the notarized build on a Mac that never had it: download, open, scan,
      remove, buy, activate.
- [ ] Update run: an installed older copy updates itself to the new one from inside the app.
- [ ] Refund and lost-key run in Polar's test mode, so the first real request is not the first try.
- [ ] Keep copies of everything that cannot be replaced: the update key, the production license
      key, the Apple certificate, Polar's recovery codes.

## 9. Small things still missing in the app

- [ ] Settings shows no version number and no way to contact support. Add both.
- [ ] No notices for the open-source libraries and fonts the app and the site use. Add a page or file.
- [ ] The low-disk and memory helpers stay registered after the app is dragged to the Trash. Make
      them remove themselves when the app is gone.
- [ ] Decide whether memory watch stays free, then say it on the site. Warnings still come from
      `osascript`, so they show Script Editor's icon; send them as the app once it is signed.
- [ ] The app bundle has no copyright line and no category.

## 10. Money, legal and launch material

- [ ] Ask a chartered accountant how to receive Polar's payouts in India (GST, the bank's purpose
      code) before the first payout. This list is not tax advice.
- [ ] Choose the name the product is sold under on the terms and privacy pages: yours or a business
      name.
- [ ] Polar charges $15 for each payment dispute, more than the product costs. A generous refund
      policy is cheaper than one dispute.
- [ ] Make a 30 to 60 second demo video with the demo data, and retake the screenshots from the
      final build.
- [ ] Count visits and downloads without tracking people: Cloudflare Web Analytics is free and uses
      no cookies. Say so on the privacy page.

Lead times to plan around: Apple enrollment and Polar's review can each take days, and search
engines take weeks to index a new domain. `storagejanitor.com` showed no owner on 2026-10-13.

## Where the facts behind this list are

- Costs and free routes: researched 2026-10-13 from Vercel's fair-use page, Cloudflare's limits
  and email-routing pages, Apple's fee-waiver page, Polar's fees page and GitHub's billing page.
  Prices move; re-check before paying.
- Competitors and positioning: read from each product's own page the same day.
- How the site is built and checked: `CLAUDE.md` section 9.
