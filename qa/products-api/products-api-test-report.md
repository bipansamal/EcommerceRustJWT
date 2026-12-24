# QA Report: Products API

- **Tester:** Padma Aangmu Lama
- **Date:** 24 December 2026
- **Environment:** Local, Docker, http://localhost:3000
- **Tool:** Postman
- **Result:** 23 tests: 19 passed, 3 failed, 1 question for the developer

## Test results

| # | Test | Expected | Actual | Status |
|---|---|---|---|---|
| 1 | Retest the 4 old register bugs | 400 | 400 | Pass (all fixed) |
| 2 | Register a new user, then the same email again | 201, then 409 | 201, then 409 | Pass |
| 3 | Admin products without a token | 401 | 401 | Pass |
| 4 | Admin products as a normal user | 403 | 403 | Pass |
| 5 | Admin products as an admin | 200 | 200 | Pass |
| 6 | Create a product, including one with 0 stock | 201 | 201 | Pass |
| 7 | Create a product with an image and open the image | 201, image opens | 201, image opens | Pass |
| 8 | Empty name, missing name, price 0, negative price, 3 decimals, negative stock | 400 | 400 | Pass |
| 9 | Create a product with a duplicate SKU | 409 | 409 | Pass |
| 10 | Create a product with the price 1234567890.12 | 201 | 400 | Fail |
| 11 | Upload a non-image file, and an image over 5 MB | 400 | 400 | Pass |
| 12 | Upload an image over 6 MB | JSON error | 413, plain text | Fail |
| 13 | List products, list categories, open one product | 200 | 200 | Pass |
| 14 | Search, category, price range, in stock, sort and pages | Correct products | Correct products | Pass |
| 15 | limit=101, page=0, wrong sort, min price above max price | 400 | 400 | Pass |
| 16 | Inactive product and wrong ID | 404 for shoppers, admin sees inactive | 404 for shoppers, admin sees inactive | Pass |
| 17 | PATCH one field | 200, other fields unchanged | 200, other fields unchanged | Pass |
| 18 | PUT all fields, then PUT with a missing field | 200, then 400 | 200, then 400 | Pass |
| 19 | Delete a product, then open it | 200, then 404 | 200, then 404 | Pass |
| 20 | Open the image of a deleted product | Not in the document | 200, image still opens | Question |
| 21 | Log out, then use the old refresh token | 200, then 401 | 200, then 401 | Pass |
| 22 | Open the admin dashboard | 200 | 500 | Fail |
| 23 | Upload, list and delete an image, then open it | 201, 200, 200, then 404 | 201, 200, 200, then 404 | Pass |

## Bugs

### Bug 1 (Low): A valid large price is rejected

- **Endpoint:** POST /admin/products
- **Steps:** Create a product with the price 1234567890.12
- **Expected:** 201, because the documented maximum is 9999999999.99
- **Actual:** 400, "Price can have at most 2 decimal places"

![Large price rejected](screenshots/test10-large-price.png)

### Bug 2 (Medium): Images over 6 MB return a plain text error

- **Endpoint:** POST /admin/products
- **Steps:** Create a product with a 7 MB image file
- **Expected:** A JSON error, because the document says all errors are JSON
- **Actual:** 413, "Failed to buffer the request body: length limit exceeded"

![Plain text error](screenshots/test12-image-over-6mb.png)

### Bug 3 (High): The admin dashboard does not open

- **Endpoint:** GET /admin/dashboard
- **Steps:** Log in as an admin and open the dashboard
- **Expected:** 200 with the user and product numbers
- **Actual:** 500, "An internal database error occurred"
- **Log:** `error occurred while decoding column 1: mismatched types; Rust type i64 (as SQL type BIGINT) is not compatible with SQL type DECIMAL`
- **Where:** `get_dashboard_stats` in `src/services/product.rs`

![Dashboard error](screenshots/test22a-dashboard.png)

## Questions

- Should a product's image be deleted when the product is deleted? It still opens after the delete.
- Do shoppers need to see `created_by`? It shows the admin's user ID.
- Should logout say "Logged out successfully" when the token is wrong?

![Image after delete](screenshots/test20-image-after-delete.png)

## Suggestions

- Use a clearer message for missing fields instead of "Failed to deserialize the JSON body".
- Return a JSON error for 405 Method Not Allowed. The response is empty now.