# Test Report: Updated Cart Page

- **Tester:** Padma Aangmu Lama
- **Date:** 31 December 2026
- **Environment:** Local, Docker backend, http://localhost:5173
- **Version:** 66f1843

**Result:** 2 passed, 8 failed. Details are in [bug-report.md](bug-report.md).

| Test code | What was done | Expected | Result | Evidence |
|---|---|---|---|---|
| TC-001 | Opened the cart without choosing an area | No delivery fee in the total | Pass (BUG-037 fixed) | [View](screenshots/TC-001-no-address.png) |
| TC-002 | Ordered without a phone number or street address | A message asks for them | Fail (BUG-015, BUG-017) | [1](screenshots/TC-002-before.png), [2](screenshots/TC-002-after.png) |
| TC-003 | Changed the quantity to 2, then back to 1 | Total updates each time | Fail (BUG-046) | [1](screenshots/TC-003-quantity-2.png), [2](screenshots/TC-003-quantity-1.png) |
| TC-004 | Compared the delivery fee on the page | Same fee everywhere | Fail (BUG-040) | [View](screenshots/TC-003-quantity-2.png) |
| TC-005 | Removed a product, then cleared the cart | Total updates, cart is empty | Fail (BUG-046), Clear cart works | [1](screenshots/TC-005-remove.png), [2](screenshots/TC-005-clear.png) |
| TC-006 | Changed the area without saving, then ordered | Order uses the new area, or asks to save | Fail (BUG-041) | [1](screenshots/TC-006-new-area.png), [2](screenshots/TC-006-receipt.png), [3](screenshots/TC-006-order-address.png) |
| TC-007 | Opened the cart as a guest | Total includes the tax | Fail (BUG-042) | [View](screenshots/TC-007-guest-cart.png) |
| TC-008 | Opened the cart on a phone | Nothing is cut off | Fail (BUG-056) | [1](screenshots/TC-008-phone-top.png), [2](screenshots/TC-008-phone-total.png) |
| TC-009 | Changed a product's stock to 3 with Edit | Low stock color, Low Stock Alerts goes up by 1 | Pass | [View](screenshots/TC-009-low-stock.png) |
| TC-010 | Signed in as another customer on the same browser | Address is empty | Fail (BUG-020) | [View](screenshots/BUG-020-other-customer.png) |

## UI review
- Clear cart deletes everything without asking "Are you sure?".
- On a phone, the blue bar stays on the screen and takes a lot of space ([View](screenshots/TC-008-phone-total.png)).
- On a phone, the address fields are in a mixed order: name, region, phone, city ([View](screenshots/TC-008-phone-top.png)).