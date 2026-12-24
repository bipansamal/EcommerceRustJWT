# EcommerceRust Backend API Docs (for React Frontend)

**Base URL:** `http://localhost:3000`
**CORS allowed by default:** `http://localhost:5173`, `http://127.0.0.1:5173` (configurable via `ALLOWED_ORIGINS` in `.env`)

All responses (both success and error) return JSON.

### Error Response Format
```json
{
  "success": false,
  "message": "Human-readable error message"
}
```

### Common HTTP Status Codes
- `200 OK` – Request succeeded
- `201 Created` – Resource created (register, create product)
- `400 Bad Request` – Invalid/missing input or malformed JSON
- `401 Unauthorized` – Missing/invalid/expired JWT, or invalid login/refresh token
- `403 Forbidden` – Valid login, but user is not an `admin`
- `404 Not Found` – Product not found (or inactive on public route)
- `409 Conflict` – Duplicate email or duplicate SKU
- `500 Internal Server Error` – Unexpected server/DB error

---

## 1. Health Check

### `GET /health`
```json
{
  "success": true,
  "message": "E-commerce API is running!"
}
```

---

## 2. Authentication Endpoints

### `POST /auth/register`
Creates a new customer account (always assigned role `"user"`).

**Request Body:**
```json
{
  "name": "Bipan Sharma",
  "email": "bipan@example.com",
  "password": "password123"
}
```
Validation:
- `name`: 1–100 characters
- `email`: valid email, trimmed & lowercased, max 255 characters
- `password`: 8–128 characters

**Response (`201 Created`):**
```json
{
  "success": true,
  "message": "User registered successfully",
  "user": {
    "id": "uuid",
    "name": "Bipan Sharma",
    "email": "bipan@example.com",
    "role": "user"
  }
}
```

---

### `POST /auth/login`

**Request Body:**
```json
{
  "email": "bipan@example.com",
  "password": "password123"
}
```

**Response (`200 OK`):**
```json
{
  "success": true,
  "message": "Login successful",
  "access_token": "eyJhbG...",
  "refresh_token": "64-char-hex-token",
  "token_type": "Bearer",
  "expires_in": 3600,
  "role": "user",
  "user": {
    "id": "uuid",
    "name": "Bipan Sharma",
    "email": "bipan@example.com",
    "role": "user"
  }
}
```

---

### `POST /auth/refresh`
Rotates the refresh token and returns a new access token + refresh token pair.

**Request Body:**
```json
{
  "refresh_token": "64-char-hex-token"
}
```

**Response (`200 OK`):** Same shape as `/auth/login` (includes `role`, `expires_in`, and `user`).

---

### `POST /auth/logout`
Revokes the given refresh token.

**Request Body:**
```json
{
  "refresh_token": "64-char-hex-token"
}
```

**Response (`200 OK`):**
```json
{
  "success": true,
  "message": "Logged out successfully"
}
```

---

### `GET /auth/profile` 🔒 Auth Required
Header: `Authorization: Bearer <access_token>`

**Response (`200 OK`):**
```json
{
  "success": true,
  "message": "Authenticated successfully",
  "user": {
    "id": "uuid",
    "name": "Bipan Sharma",
    "email": "bipan@example.com",
    "role": "user",
    "created_at": "2026-12-24T06:30:00Z"
  }
}
```

---

## 3. Public Product Endpoints (Storefront)

Only active products (`is_active = true`) are returned on public routes.

### `GET /products`
Supports pagination, filtering, search, and sorting via query parameters:

| Param | Type | Default | Description |
|-------|------|---------|-------------|
| `page` | integer | `1` | Page number (min `1`) |
| `limit` | integer | `12` | Items per page (`1`–`100`) |
| `category` | string | – | Exact category match |
| `search` | string | – | Matches `name`, `description`, or `sku` |
| `min_price` | number | – | Minimum price (inclusive) |
| `max_price` | number | – | Maximum price (inclusive) |
| `in_stock` | boolean | – | Set `true` to return only `stock > 0` |
| `sort` | string | `newest` | `newest`, `oldest`, `price_asc`, `price_desc`, `name_asc`, `name_desc` |

Example: `GET /products?category=Electronics&search=phone&min_price=100&sort=price_asc&page=1&limit=12`

**Response (`200 OK`):**
```json
{
  "success": true,
  "data": [
    {
      "id": "uuid",
      "name": "Wireless Headphones",
      "description": "Noise-cancelling over-ear headphones",
      "price": 129.99,
      "stock": 25,
      "category": "Electronics",
      "image_url": "https://example.com/images/headphones.jpg",
      "sku": "ELEC-001",
      "is_active": true,
      "created_by": "admin-uuid",
      "created_at": "2026-12-24T06:35:00Z",
      "updated_at": "2026-12-24T06:35:00Z"
    }
  ],
  "pagination": {
    "page": 1,
    "limit": 12,
    "total": 1,
    "total_pages": 1
  }
}
```

### `GET /products/categories`
Returns distinct categories of active products (for filter dropdowns).
```json
{
  "success": true,
  "data": ["Clothing", "Electronics", "Footwear"]
}
```

### `GET /products/{id}`
Returns a single active product by ID (`404` if missing or inactive).

---

## 4. Admin Endpoints 🔒 Admin Role Required

All `/admin/*` endpoints require:
```
Authorization: Bearer <access_token>
```
The backend verifies both the JWT **and** the user's live `role = 'admin'` in MySQL.

### Promoting a User to Admin (MySQL)
Because `/auth/register` always creates normal `'user'` accounts, promote your first admin manually in MySQL:
```sql
UPDATE users SET role = 'admin' WHERE email = 'admin@example.com';
```
Then log in again (or call `/auth/refresh`) to get a token with `role: "admin"`.

---

### `GET /admin/dashboard`
**Response (`200 OK`):**
```json
{
  "success": true,
  "message": "Welcome to the admin dashboard",
  "admin": {
    "id": "uuid",
    "name": "Admin User",
    "email": "admin@example.com",
    "role": "admin"
  },
  "stats": {
    "total_users": 10,
    "total_products": 42,
    "active_products": 38,
    "low_stock_products": 5
  }
}
```

---

### `GET /admin/products`
Same query parameters as `GET /products`, plus optional `is_active=true` or `is_active=false` (omitting returns both active and inactive products).

---

### `GET /admin/products/{id}`
Returns any product by ID (including inactive ones).

---

### `POST /admin/products`
Creates a new product. Supports **two modes**:

**Mode A (Recommended): Single-step `multipart/form-data` with local image upload**
Send `form-data` with fields:
- `name` (Text, required)
- `price` (Text, required)
- `stock` (Text, required)
- `category` (Text, required)
- `description` (Text, optional)
- `sku` (Text, optional)
- `is_active` (Text, optional: `true`/`false`, default `true`)
- `image` (File, optional — JPEG/PNG/GIF/WebP, max 5 MB)

When `image` is attached, the backend **automatically** saves the image in MySQL (`product_images`) and generates `image_url` on the product inside a single transaction (if product creation fails, e.g., duplicate SKU, the image is rolled back automatically).

**Mode B: `application/json` (external URL or pre-uploaded URL)**
```json
{
  "name": "Wireless Headphones",
  "description": "Noise-cancelling over-ear headphones",
  "price": 129.99,
  "stock": 25,
  "category": "Electronics",
  "image_url": "https://example.com/images/headphones.jpg",
  "sku": "ELEC-001",
  "is_active": true
}
```
Required fields: `name`, `price`, `stock`, `category`.
Optional fields: `description`, `image_url` (`http://`, `https://`, or `/uploads/...`), `sku` (must be unique), `is_active` (defaults to `true`).

Validation rules:
- `name`: 1–150 chars
- `description`: max 5000 chars
- `price`: positive number, max 2 decimal places, max `9999999999.99`
- `stock`: integer `>= 0`
- `category`: 1–100 chars
- `image_url`: max 500 chars, starts with `http://`, `https://`, or `/uploads/`
- `sku`: max 64 chars, unique

**Response (`201 Created`):**
```json
{
  "success": true,
  "message": "Product created successfully",
  "data": { /* Product object */ }
}
```

---

### `PUT /admin/products/{id}`
Full replacement update of a product (same required body fields as `POST /admin/products`).

### `PATCH /admin/products/{id}`
Partial update – send only the fields you want to change. Supports both `application/json` and `multipart/form-data` (attach an `image` file to replace the product image automatically). Sending `""` for `description`, `image_url`, or `sku` clears that field to `null`.

```json
{
  "price": 119.99,
  "stock": 40,
  "is_active": false
}
```

**Response (`200 OK`):**
```json
{
  "success": true,
  "message": "Product updated successfully",
  "data": { /* Updated Product object */ }
}
```

---

### `DELETE /admin/products/{id}`
Permanently deletes a product.

**Response (`200 OK`):**
```json
{
  "success": true,
  "message": "Product deleted successfully"
}
```

---

### `POST /admin/uploads` 🔒 Admin Only
Upload a product image from a local computer (stored in MySQL `product_images` table).
- **Accepted formats:** JPEG, PNG, GIF, WebP (verified by file magic bytes; SVG is blocked)
- **Max file size:** `5 MB`
- **Content-Type:** `multipart/form-data` with file field named **`image`** (or `file`), or raw binary `image/*`

**Response (`201 Created`):**
```json
{
  "success": true,
  "message": "Image uploaded successfully",
  "data": {
    "id": "image-uuid",
    "filename": "headphones.jpg",
    "content_type": "image/jpeg",
    "size_bytes": 124567,
    "image_url": "http://localhost:3000/uploads/image-uuid",
    "uploaded_by": "admin-uuid",
    "created_at": "2026-12-24T07:00:00Z"
  }
}
```
Use the returned `data.image_url` when calling `POST /admin/products` or `PATCH /admin/products/{id}`.

### `GET /admin/uploads` 🔒 Admin Only
Lists uploaded image metadata (without raw binary data).

### `DELETE /admin/uploads/{id}` 🔒 Admin Only
Deletes an uploaded image from MySQL.

### `GET /uploads/{id}` (Public)
Serves the raw image bytes with its `Content-Type` header so React can display it directly:
```jsx
<img src={product.image_url} alt={product.name} />
```

---

## 5. React Integration Example (`fetch`)

```js
const API_URL = "http://localhost:3000";

// 1. Upload image from <input type="file" /> (Admin only)
async function uploadProductImage(file, accessToken) {
  const formData = new FormData();
  formData.append("image", file);

  const res = await fetch(`${API_URL}/admin/uploads`, {
    method: "POST",
    headers: {
      Authorization: `Bearer ${accessToken}`,
      // Do NOT set Content-Type manually for FormData — browser adds boundary automatically
    },
    body: formData,
  });

  const data = await res.json();
  if (!res.ok) throw new Error(data.message || "Image upload failed");
  return data.data.image_url;
}

// 2. Create product (Admin)
async function createProduct(product, accessToken) {
  const res = await fetch(`${API_URL}/admin/products`, {
    method: "POST",
    headers: {
      "Content-Type": "application/json",
      Authorization: `Bearer ${accessToken}`,
    },
    body: JSON.stringify(product),
  });

  const data = await res.json();
  if (!res.ok) throw new Error(data.message || "Request failed");
  return data.data;
}

// Fetch storefront products
async function fetchProducts({ page = 1, search = "", category = "" } = {}) {
  const params = new URLSearchParams({ page: String(page), limit: "12" });
  if (search) params.set("search", search);
  if (category) params.set("category", category);

  const res = await fetch(`${API_URL}/products?${params}`);
  const data = await res.json();
  if (!res.ok) throw new Error(data.message || "Failed to load products");
  return data; // { success, data: Product[], pagination }
}
```
