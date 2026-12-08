Recorded from EODHD on 2026-11-29 with its public demo key (`api_token=demo`), which covers a few
US symbols only.

- `eod_daily_aapl.json`: `eod/AAPL.US?period=d&from=2026-10-01`, 41 trading days with
  `adjusted_close`.
- `eod_lse_on_demo_key_403.txt`: `eod/VUSA.LSE` on the demo key (HTTP 403): London symbols need a
  real key (the free plan has them).
- `eod_bad_key_401.txt`: a wrong key (HTTP 401).
