# Quote page resolution (#212)

The parser verified quote wording against the chapter but kept the page number from the model. A quote found on page 1 could therefore open page 2.

## Fix

`parse_answer` and `parse_feedback` now call `verify_quote`. The page comes from `page_at` on the matched text. An unmatched quote keeps `verified: false` and clears `page`. A quote that spans pages and has no single page keeps no page link. The two lesson quote views also require `verified` before showing a page button.

## Checks run

- `cargo fmt --all -- --check`: pass.
- `cargo clippy -p gzre-teaching --all-targets -- -D warnings`: pass.
- `cargo test -p gzre-teaching`: 65 passed, 0 failed.
- `cd ui && npm run build`: pass.

## Not run

- Desktop click-through for saved and new answers in the Mac app, including EPUB and PDF fixtures.
- VoiceOver check of the quote footer.

The parser tests cover the issue example, wrong and out-of-range model pages, repeated text, a passage across pages, unmatched wording, short text and `parse_feedback`.
