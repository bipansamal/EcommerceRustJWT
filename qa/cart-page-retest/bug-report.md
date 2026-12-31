# Bug Report: Updated Cart Page

Bug IDs continue from the frontend retest.

## Old bugs

| Bug ID | Bug | Severity | Status | Evidence |
|---|---|---|---|---|
| BUG-015 | Order is placed without a phone number or address | High | Still open | [View](screenshots/TC-002-after.png) |
| BUG-017 | Receipt total leaves out the delivery fee when the address is not saved | High | Still open | [View](screenshots/TC-002-after.png) |
| BUG-020 | Another customer on the same browser sees the last customer's address and phone | High | Still open | [View](screenshots/BUG-020-other-customer.png) |
| BUG-021 | Order list shows no products | High | Still open | [View](screenshots/TC-006-order-address.png) |
| BUG-037 | Total includes the delivery fee before an area is chosen | Medium | Fixed | [View](screenshots/TC-001-no-address.png) |
| BUG-040 | Different delivery fees are shown for the same address (Rs. 60 and Rs. 100) | High | Still open | [View](screenshots/TC-003-quantity-2.png) |
| BUG-041 | Order goes to the old address when the area is changed but not saved | High | Still open | [1](screenshots/TC-006-receipt.png), [2](screenshots/TC-006-order-address.png) |
| BUG-042 | Guest cart total leaves out the tax | Medium | Still open | [View](screenshots/TC-007-guest-cart.png) |
| BUG-046 | Total is one step behind after changing the quantity or removing a product | High | Still open | [1](screenshots/TC-003-quantity-2.png), [2](screenshots/TC-003-quantity-1.png), [3](screenshots/TC-005-remove.png) |

## New bugs

| Bug ID | Bug | Severity | Status |
|---|---|---|---|
| BUG-056 | Product name is cut off in the cart on a phone | Low | Open |

### BUG-056: Product name is cut off in the cart on a phone

- **Steps:** Open the cart with an Electric Rice Cooker on iPhone SE size
- **Expected:** The product name can be read
- **Actual:** Only "Electri..." shows
- **Evidence:** [View](screenshots/TC-008-phone-top.png)