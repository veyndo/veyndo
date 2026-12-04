# Bulk exports

A bulk export writes one resource of a shop as NDJSON or CSV in a durable background job on the
[catalogue import](catalog-imports.md) worker lane.

| Request | Purpose |
| --- | --- |
| `POST /api/merchant/exports` `{"resource":"orders","format":"csv"}` | create a job |
| `GET /api/merchant/exports`, `…/{id}` | progress (`queued`, `running`, `completed`, `failed`, `cancelled`) |
| `POST /api/merchant/exports/{id}/cancel` | stop it |
| `GET /api/merchant/exports/{id}/download` | stream the completed file |

Resources are `products`, `variants`, `categories` (`catalog.read`), `customers`
(`customers.read`, `customers.pii`) and `orders` (`orders.read`, `customers.pii`). Optional
`customType` and `customFilter` narrow the rows by indexed [custom fields](custom-fields.md).
At most three exports per shop run at once; files are kept for seven days.

## Batches and resumption

The worker leases the job that advanced least recently, so exports of several shops take turns.
One step reads a keyset page of 500 rows by id through the owning component (explicit columns,
never credentials), encodes it and commits the chunk together with the cursor and counts. A crash
resumes after the last committed batch and never writes a row twice. The creator's current rights
are rechecked before every batch and at download. CSV fields are quoted when needed and a leading
`=`, `+`, `-` or `@` is neutralized for spreadsheets; nested values are written as JSON. Every row
includes its `custom` values.
