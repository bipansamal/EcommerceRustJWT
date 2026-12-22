QA Report: Authentication APIs

- **Tester:** Padma Aangmu Lama
- **Date:** 22 December 2026
- **Environment:** Local, Docker, http://localhost:3000
- **Tool:** Postman
- **Result:** 16 test cases run, 14 passed, 2 failed, 4 bugs found

Test results:

| # | Test | Expected | Actual | Status |
|---|---|---|---|---|
| 1 | Register a new user | 200 | 200 | Pass |
| 2 | Register with an existing email | 400 | 400 | Pass |
| 3 | Register with a missing field | 422 | 422 | Pass |
| 4 | Register with empty values, invalid email, short password | 400 or 422 | 200 | Fail |
| 5 | Register with a name over 100 characters | Clear validation message | 400 with raw database error | Fail |
| 6 | Login with correct details | 200 and both tokens | 200 and both tokens | Pass |
| 7 | Login with a wrong password | 401 | 401 | Pass |
| 8 | Login with an unregistered email | 401 | 401 | Pass |
| 9 | Profile with a valid token | 200 | 200 | Pass |
| 10 | Profile without a token | 401 | 401 | Pass |
| 11 | Profile with a changed token or a refresh token | 401 | 401 | Pass |
| 12 | Profile with an expired access token | 401 | 401 | Pass |
| 13 | Refresh with a valid token, then open the profile | 200 | 200 | Pass |
| 14 | Reuse an old refresh token | 401 | 401 | Pass |
| 15 | Refresh with a wrong token, empty token or access token | 401 | 401 | Pass |
| 16 | Refresh with an expired refresh token | 401 | 401 | Pass |

For tests 12 and 16, token expiry was temporarily set to 60 seconds in the local .env file.

## Bugs (all in POST /auth/register)

### Bug 1 (High): Empty name, email and password are accepted

An empty name and password returns 200:

![Empty name and password](screenshots/bug1-empty-name-password.png)

An empty email is saved too, so sending it again returns "Email already registered":

![Empty email](screenshots/bug1-empty-name-email-password.png)

### Bug 2 (Medium): Invalid email format is accepted

![Invalid email](screenshots/bug2-invalid-email.png)

### Bug 3 (Medium): One-character password is accepted

![Short password](screenshots/bug3-short-password.png)

### Bug 4 (Medium): A 120-character name returns a raw database error

![Database error](screenshots/bug4-database-error.png)

Suggestions:

- Return errors as JSON, like the success responses.
- Use a clearer message for missing fields.
- Add the missing `.env.example` file.
- Correct the folder name in the setup steps to `EcommerceRustJWT`.
- Add the `role` field in the login response to the API document.

