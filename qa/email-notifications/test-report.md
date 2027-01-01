# Test Report: Email Notifications

- **Tester:** Padma Aangmu Lama
- **Date:** 31 December 2026
- **Environment:** Local, Docker backend, http://localhost:5173, Postman, Gmail
- **Version:** 66f1843

**Result:** 9 passed, 1 failed, 4 bugs. Details are in [bug-report.md](bug-report.md).

| Test code | What was done | Expected | Result | Evidence |
|---|---|---|---|---|
| TC-001 | Signed up with a new email | Welcome email arrives | Pass | [1](screenshots/TC-001-signed-up.png), [2](screenshots/TC-001-welcome-email.png) |
| TC-002 | Signed up with an email that already exists | Error message, no second email | Pass | [1](screenshots/TC-002-email-exists.png), [2](screenshots/TC-006-log.png) |
| TC-003 | Placed an order | Email has the right order ID, product and total | Pass (BUG-002 found) | [1](screenshots/TC-003-cart.png), [2](screenshots/TC-003-receipt.png), [3](screenshots/TC-003-order-email.png) |
| TC-004 | Placed an order with 2 products and a promo code | Email shows both products, the discount and the total | Fail (BUG-001) | [1](screenshots/TC-004-receipt.png), [2](screenshots/TC-004-promo-email.png) |
| TC-005 | Tried to order a sold-out product | Error message, no email | Pass | [1](screenshots/TC-005-order-failed.png), [2](screenshots/TC-005-inbox.png) |
| TC-006 | Placed an order with the internet off | Order is placed without the email | Pass (BUG-003 found) | [1](screenshots/TC-006-order-no-email.png), [2](screenshots/TC-006-log.png), [3](screenshots/TC-006-inbox.png) |
| TC-007 | Signed up with the internet off | Account is created without the email | Pass | [1](screenshots/TC-007-signup-no-email.png), [2](screenshots/TC-007-log.png) |
| TC-008 | Signed up with a Nepali name | Name shows correctly in the email | Pass | [1](screenshots/TC-008-nepali-name.png), [2](screenshots/TC-008-nepali-email.png) |
| TC-009 | Sent a forgot password request | Reset email still arrives | Pass (BUG-004 found) | [1](screenshots/TC-009-forgot-password.png), [2](screenshots/TC-009-reset-email.png), [3](screenshots/TC-009-unknown-email.png) |
| TC-010 | Placed an order through the API | Email has the right order ID, product and total | Pass | [1](screenshots/TC-010-api-order-1.png), [2](screenshots/TC-010-api-order-2.png), [3](screenshots/TC-010-api-order-3.png), [4](screenshots/TC-010-order-email.png) |

## Suggestions
- Use the name UrbanMarket in the emails instead of "Our Store" and "The Store Team".
- Add "Rs.", the delivery address and the payment method to the order email.
- Send an email when an order is shipped, delivered or cancelled.
- The sender name is still "SMPT" (already reported in the reset password retest).