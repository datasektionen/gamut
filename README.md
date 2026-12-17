# gamut

Web service for managing committee cards (name, colors, icon) for Datasektionen.
Written in Rust with Actix Web. API-token validation via Hive.

## API

All API routes are under `/api` and require a bearer token:

```
Authorization: Bearer <token>
```

The token is provisioned by Hive and must have the `read` permission.

### `GET /api/list`

Returns the ids of all committees.

```json
["dkm", "djul", "data"]
```

### `GET /api/committee/{id}`

Returns a single committee. `404` if it does not exist.

```json
{
  "id": "data",
  "name": "datasektionen",
  "foreground_color": "#FFFFFF",
  "background_color": "#00693E",
  "highlight_color": "#FFD200",
  "svg_icon": "<svg ...>...</svg>"
}
```

### `POST /api/committee/palette`

Body: JSON array of committee ids. Returns the matching committees (unknown
ids are omitted).

```json
["data", "djul"]
```

### `POST /api/committee/icon`

Body: JSON array of committee ids. Returns the matching icons.

```json
["data", "djul"]
```

### `GET /api/committee/{id}/icon`

Returns the raw SVG icon of a committee with `Content-Type: image/svg+xml`.
`404` if it does not exist.

## Web routes

The web UI is session-authenticated through the OIDC login flow
(`/auth/callback`). Routes under `/web` additionally require permissions from
the session:

| Route | Method | Permission |
| --- | --- | --- |
| `/web/new` | GET, POST | `edit` (unscoped) or `admin` |
| `/web/{id}/edit` | GET, POST | `edit` scoped to `{id}`, or `admin` |
| `/web/{id}/delete` | GET | `edit` scoped to `{id}`, or `admin` |
| `/web/{id}` | DELETE | `edit` scoped to `{id}`, or `admin` |

Permissions come from the OIDC token as `{ id, scope }` pairs; `admin` grants
everything.

## Dev

```sh
docker compose up --build
```
