# Bug Report: Email Notifications

| Bug ID | Bug | Severity | Status |
|---|---|---|---|
| BUG-001 | Order email leaves out tax, delivery fee and discount | Medium | Open |
| BUG-002 | Order time in the email is in UTC, not Nepal time | Low | Open |
| BUG-003 | A failed email is never sent again | Medium | Open |
| BUG-004 | Forgot password response time shows if an email has an account | Medium | Open |

### BUG-001: Order email leaves out tax, delivery fee and discount

- **Steps:** Place an order with a promo code, then open the email
- **Expected:** Email shows the tax, delivery fee and discount, so the prices add up
- **Actual:** Products add up to 16,898, but the total is 17,504.94 with no explanation
- **Evidence:** [Receipt](screenshots/TC-004-receipt.png), [Email](screenshots/TC-004-promo-email.png)

### BUG-002: Order time in the email is in UTC, not Nepal time

- **Steps:** Place an order at 6:23 PM Nepal time, then open the email
- **Expected:** Email shows 6:23 PM
- **Actual:** Email shows 12:38:39 UTC
- **Evidence:** [View](screenshots/TC-003-order-email.png)

### BUG-003: A failed email is never sent again

- **Steps:** Turn off the internet, place an order, turn the internet back on
- **Expected:** The email is sent again when the connection is back
- **Actual:** The email never arrives
- **Evidence:** [Log](screenshots/TC-006-log.png), [Inbox](screenshots/TC-006-inbox.png)

### BUG-004: Forgot password response time shows if an email has an account

- **Steps:** Send POST /auth/forgot-password with a registered email, then with an unknown email
- **Expected:** Both take about the same time
- **Actual:** Registered email takes 5.28 s, unknown email takes 0.12 s
- **Evidence:** [Registered](screenshots/TC-009-forgot-password.png), [Unknown](screenshots/TC-009-unknown-email.png)