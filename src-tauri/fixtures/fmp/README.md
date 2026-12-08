Recorded from FMP's `stable` API on 2026-11-29 with a free-plan key (key redacted; none of
these bodies contain it).

- `search_vusa.json`, `search_ulvr.json`: `search-symbol` finds London lines on the free plan
  (VUSA.L quoted in GBP, ULVR.L in GBp, i.e. pence).
- `quote_aapl.json`, `adjusted_aapl.json`: `quote` and `historical-price-eod/dividend-adjusted`
  (from 2026-10-01) for a US symbol.
- `quote_vusa_free_plan_402.txt`: what `quote` and the history answer for any `.L` symbol on the
  free plan (HTTP 402): London prices need a paid FMP plan.
