# clickme-rs

A very simple Rust demo comparing **direct** vs **buffered** write strategies for a high-throughput click counter. Inspiration from https://lizard.click

Page - https://nangosha.com/click-me

### Run

```bash
cargo run
# Server starts on http://localhost:8003
```

## API

### `POST /click`

```json
{ "count": 100, "mode": "direct" }
{ "count": 100, "mode": "buffered" }
```

- **direct** — writes to DB on every request. 
- **buffered** — increments an in-memory atomic and returns immediately. A background task flushes to DB every 100ms.

`count` defaults to 1 if omitted. `mode` defaults to `direct` if omitted.

### `GET /clicks`

Returns the confirmed total from the DB.

```json
{ "total": 9800 }
```

Note: in buffered mode this may lag up to 100ms behind the true count — approximations are acceptable here.


## Load testing
```bash
while true; do
  curl -s -X POST http://localhost:8003/click \
    -H "Content-Type: application/json" \
    -d '{"count": 1, "mode": "direct"}' &
done
```

Same load via buffered — DB should show at most one write per 100ms regardless of request rate:
```bash
while true; do
  curl -s -X POST http://localhost:8003/click \
    -H "Content-Type: application/json" \
    -d '{"count": 1, "mode": "buffered"}' &
done
```

Or simulate a JS frontend batching clicks before sending:
```bash
curl -X POST http://localhost:8003/click \
  -H "Content-Type: application/json" \
  -d '{"count": 10000, "mode": "buffered"}'
```


## Architecture

```
POST /click
    │
    ├─ direct ──► increment_clicks(pool, count) ──► Postgres UPDATE
    │
    └─ buffered ─► active.fetch_add(count)   (returns immediately)
                        │
                   [every 100ms]
                        │
                   swap() ──► count = active, active = 0
                        │
                   increment_clicks(pool, count) ──► Postgres UPDATE
```

Write failures in buffered mode are logged and dropped — the counter is an approximation and does not require exact durability.
