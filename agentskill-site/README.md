# Agentskill Site

The website of Agentskill: a start page, examples, and the documentation. It is
a static Astro site without analytics, cookies, or requests to other servers.

## Where The Text Comes From

The site keeps no copy of text that exists elsewhere in the repository.

| On the site                                  | Source                                                  |
| -------------------------------------------- | ------------------------------------------------------- |
| Summary, install commands, prompt, languages | `README.md`                                             |
| Documentation                                | `agentskill-docs/*.md` and sections of `README.md`      |
| Command help and evidence                    | The program, kept in `src/data/captures/`               |
| Example repositories                         | Fixtures in `agentskill-skill/` and `agentskill-tests/` |
| Example documents                            | `examples/*/document.md`, or the fixture                |

A new file in `agentskill-docs/` needs an entry in `src/lib/docs.ts`. The tests
and the build fail when an entry, a section, a link, a command, or an option is
missing.

`pnpm capture` runs the program from `target/debug`, or from `AGENTSKILL_BIN`,
and updates the captures. `pnpm capture:check` only compares, and CI runs it. Run
`cargo build` and `pnpm capture` after a change to the help, the evidence, or the
version.

## Examples

Each folder in `examples/` has an `example.json` with the fixture, the evidence
to show, and the texts of the document that rest on it. The program never writes
a document, so `document.md` follows the rules of the skill instead, and the tests
fail when `agentskill validate` does not accept it. They also fail when a rule has
no citation, or when its evidence has no source or is only inferred.

## Development

Node.js 24 and pnpm 11.15 or newer are required.

```bash
pnpm install
pnpm dev
```

| Command                 | Checks                                                          |
| ----------------------- | --------------------------------------------------------------- |
| `pnpm format:check`     | Formatting                                                      |
| `pnpm lint`             | Lint rules and types                                            |
| `pnpm test`             | Text sources, examples, and scripts                             |
| `pnpm build`            | The static site in `dist/`                                      |
| `pnpm test:integration` | Links, metadata, policy, punctuation, and sizes in `dist/`      |
| `pnpm test:e2e`         | Layout, contrast, keyboard, themes, and no scripts, in Chromium |

`pnpm verify` runs all of them. The browser comes from
`pnpm exec playwright install chromium`, or from the path in `CHROME_PATH`.

[`DESIGN.md`](DESIGN.md) describes the design.

## Deployment

Nothing is deployed yet. The `Deploy` job runs only on `main`, never for a pull
request, and only when the repository variable `SITE_DEPLOY` is `true`. To turn it
on:

1. Choose the address and set it in `site.config.mjs`. The address there now is a
   placeholder, and the job refuses it.
2. Create a Cloudflare Pages project named `agentskill` with that address.
3. Add the repository secrets `CLOUDFLARE_API_TOKEN` (with the Cloudflare Pages
   Edit permission) and `CLOUDFLARE_ACCOUNT_ID`.
4. Set the repository variable `SITE_DEPLOY` to `true`.

`public/_headers` holds the response headers in the format of Cloudflare Pages.
Another host needs them in its own format.

## Fonts

Lora and Fira Mono are served from the site, limited to Latin characters. Both
are under the SIL Open Font License. The licenses are in `src/assets/fonts/`.

## License

MIT. See [`LICENSE`](../LICENSE).
