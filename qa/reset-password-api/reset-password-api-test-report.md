# QA Report: Forgot Password & Reset Password APIs

- **Tester:** Padma Aangmu Lama
- **Date:** 30 December 2026 (retested the same day after the email fix)
- **Environment:** Local, Docker, http://localhost:3000
- **Tool:** Postman, browser
- **Result:** 16 tests: 15 passed, 1 failed

## Forgot Password API

| # | Test | Expected | Actual | Status |
|---|---|---|---|---|
| TC-001 | Registered email | 200 | 200 | Pass |
| TC-002 | Reset email arrives in Gmail (retest) | Email with reset link | Email arrived | Pass |
| TC-003 | Unregistered email | 200, same message | 200, same message | Pass |
| TC-004 | Invalid email format | 400 | 400 | Pass |
| TC-005 | Empty email | 400 | 400 | Pass |
| TC-006 | Send 6 requests for one email | 429 on the 6th | 429 on the 6th | Pass |

## Reset Password API

| # | Test | Expected | Actual | Status |
|---|---|---|---|---|
| TC-007 | Fake token | 400 | 400 | Pass |
| TC-008 | Password under 8 characters | 400 | 400 | Pass |
| TC-009 | Empty token | 400 | 400 | Pass |
| TC-010 | Valid token and new password | 200 | 200 | Pass |
| TC-011 | Use the same token again | 400 | 400 | Pass |
| TC-012 | Log in with the old password | 401 | 401 | Pass |
| TC-013 | Log in with the new password | 200 | 200 | Pass |
| TC-014 | Use the old refresh token after reset | 401 | 401 | Pass |
| TC-015 | Expired token | 400 | 400 | Pass |
| TC-016 | Open the link from the email | Page to set a new password | Homepage opens | Fail |

TC-010, TC-011 and TC-015 were tested before the email fix, with test tokens added in the local database.

## Bugs

### Bug 1 (High): Password reset email is not sent

- **Status:** Fixed
- **Before:** 200 OK, but no email arrived
- **Retest:** The email arrived in the Gmail inbox

### Bug 2 (High): Reset link opens the homepage

- **Status:** Open
- **Steps:** Request a password reset, then click the link in the email
- **Expected:** A page to set a new password
- **Actual:** The homepage opens
- **Impact:** Users cannot reset their password on the website

### Bug 3 (Low): Wrong sender name in the email

- **Status:** Open
- **Expected:** The store name, such as UrbanMarket
- **Actual:** The sender name is "SMPT"

## Screenshots

### Setup

Register the test user:

![Register user](screenshots/setup-1-register-user.png)

Log in before the reset:

![Login before reset](screenshots/setup-2-login-before-reset.png)

### TC-001: Registered email

![TC-001](screenshots/TC-001-registered-email.png)

### TC-002: Reset email arrives in Gmail

![TC-002 response](screenshots/TC-002-retest-response.png)

![TC-002 email](screenshots/TC-002-retest-email.png)

### TC-003: Unregistered email

![TC-003](screenshots/TC-003-unregistered-email.png)

### TC-004: Invalid email format

![TC-004](screenshots/TC-004-invalid-email.png)

### TC-005: Empty email

![TC-005](screenshots/TC-005-empty-email.png)

### TC-006: Send 6 requests for one email

![TC-006](screenshots/TC-006-rate-limit.png)

### TC-007: Fake token

![TC-007](screenshots/TC-007-fake-token.png)

### TC-008: Password under 8 characters

![TC-008](screenshots/TC-008-short-password.png)

### TC-009: Empty token

![TC-009](screenshots/TC-009-empty-token.png)

### TC-010: Valid token and new password

![TC-010](screenshots/TC-010-reset-password.png)

### TC-011: Use the same token again

![TC-011](screenshots/TC-011-reuse-token.png)

### TC-012: Log in with the old password

![TC-012](screenshots/TC-012-login-old-password.png)

### TC-013: Log in with the new password

![TC-013](screenshots/TC-013-login-new-password.png)

### TC-014: Use the old refresh token after reset

![TC-014](screenshots/TC-014-old-refresh-token.png)

### TC-015: Expired token

![TC-015](screenshots/TC-015-expired-token.png)

### TC-016: Open the link from the email

![TC-016](screenshots/reset-link-opens.png)