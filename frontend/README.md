# UrbanMarket: Frontend (`urbanmarket-storefront`)

React + TypeScript storefront and role-based Admin Panel for **UrbanMarket** (prices in Nepali Rupees `Rs.`), built with Vite, Tailwind CSS, Zustand, TanStack Query, and Leaflet, and connected to the Rust Axum + MySQL REST backend.

## Features

- **Storefront & Discovery**:
  - Promotional Hero slider (customizable live from the Admin Panel) and CG Digital-style pastel category bento and deal showcases.
  - Real-time search bar (`Ctrl + K` shortcut) with clickable category filters and instant product suggestions.
  - Hairline-separated **Filters** sidebar (category, min/max `Rs.` price presets, in-stock toggle, sort order), removable active filter chips, and `3-col` / `4-col` grid density toggle.
  - Borderless product tiles with inline `- qty +` cart controls, wishlist saving, and quick **Compare** selection.
- **Product Detail Experience**:
  - Cursor-tracking hover zoom and `View larger` lightbox overlay plus multi-view thumbnail selector.
  - **At a glance** specs summary, searchable **Specifications** table, expandable monthly EMI estimator, and collectible promo coupons.
  - Pre-purchase Nepal city shipping estimator, 5-star rating distribution bars, sortable customer reviews, related products, and a **Recently viewed** shelf.
- **Side-by-Side Comparison**:
  - Floating **Compare** tray supporting up to 3 products at a time with a comparison table highlighting best value, top ratings, stock availability, and key specs.
- **Authentication, Cart & Distance Checkout**:
  - JWT access-token + refresh-token rotation (`/auth/register`, `/auth/login`, `/auth/refresh`, `/auth/profile`, `/auth/logout`).
  - Guests can browse, customize cart name, and add items locally; guest items sync automatically to `/cart/items` upon signing in.
  - Interactive Leaflet map & locality presets (`Kathmandu Valley` and `All Nepal`) calculating distance-based delivery fees from the Kathmandu hub, payment options (`Cash on Delivery`, `eSewa`), promo code validation, and printable order receipts.
  - **Purchase History** synced with `GET /orders`, order timeline inspection (`GET /orders/{id}`), order cancellation (`POST /orders/{id}/cancel`), and one-click reorder.
- **Admin Panel (`#admin`, requires `role === "admin"`)**:
  - Dashboard KPIs, product CRUD with MySQL image upload (`multipart/form-data`) or image URL, inline stock updates, bulk CSV product import, media library manager, Hero banner editor, promo code manager, and full **Order Management** (`/admin/orders` status workflow and item quantity edits).

## Tech stack

- **React 19** + **TypeScript** (`~7.0`), bundled with **Vite 8**
- **Tailwind CSS v4** (`@tailwindcss/vite`)
- **TanStack Query v5** (`@tanstack/react-query`) for catalog and admin server state
- **Zustand v5** for cart, auth, orders, wishlist, promos, comparison, and UI state
- **Leaflet** for interactive Nepal delivery pin selection
- **Vitest + React Testing Library + jsdom** for unit and integration tests

## Requirements

- **Node.js 18+** (`node -v`)
- Running **UrbanMarket Rust + MySQL backend** on `http://127.0.0.1:3000` for live API data, authentication, persistent carts, orders, and admin tools.

## Local setup

1. Install dependencies inside the frontend folder:

```powershell
cd Z:\E-commerceanti\frontend
npm install
```

2. Environment configuration (optional for local dev):

By default in development, `vite.config.ts` proxies `/auth`, `/products`, `/uploads`, `/cart`, `/orders`, `/admin`, and `/health` to `http://127.0.0.1:3000`.
See `.env.example` if you want to point `VITE_API_BASE_URL` at a custom backend URL (such as a deployed server):

```env
# Leave unset in local development to use the Vite dev proxy to http://127.0.0.1:3000.
# VITE_API_BASE_URL=http://127.0.0.1:3000
```

3. Start the backend first (Docker Compose inside `Z:\E-commerceanti\EcommerceRustJWT`), then start the frontend dev server:

```powershell
npm run dev
```

Open **`http://localhost:5173/`** in your browser.

> If Vite reports a leftover lock file (`vite:command-lock`) after an unexpected shutdown, run `npm run dev -- --bypass-lock` or remove the `.json` file inside `node_modules/.vite/lock/`.

## Scripts

| Command | Description |
|---|---|
| `npm run dev` | Start the Vite development server on port `5173` |
| `npm run build` | Run TypeScript type-checking and build production bundle to `dist/` |
| `npm run preview` | Preview the `dist/` production build locally with proxy routes enabled |
| `npm run typecheck` | Run `tsc --noEmit` without emitting JS |
| `npm test` | Run Vitest in watch mode |
| `npm run test:run` | Run all Vitest unit and integration tests once |

## Mock query flags for UI testing

If testing catalog UI states in `fetchProducts` (`src/api/products.ts`), you can append query parameters:

- `http://localhost:5173/?mock=error`: Triggers the catalog error state with retry button
- `http://localhost:5173/?mock=empty`: Triggers the empty catalog state

## Project structure

```text
src/
├── api/                   # REST clients & token management
│   ├── client.ts          # fetch wrapper, Bearer auth, automatic /auth/refresh rotation
│   ├── tokens.ts          # Access & refresh token storage helpers
│   ├── auth.ts            # Register, login, profile, logout endpoints
│   ├── products.ts        # Public & admin product endpoints + URL normalization
│   ├── admin.ts           # Admin dashboard, pagination, CSV import, media uploads
│   ├── cart.ts            # /cart & /cart/items REST integration
│   └── orders.ts          # Customer /orders & admin /admin/orders REST integration
├── components/            # UI components & modals
│   ├── Header.tsx         # Sticky search bar (Ctrl+K), suggestions, account & department bar
│   ├── Hero.tsx           # Discount carousel with quick product/category actions
│   ├── Showcase.tsx       # Pastel category bento, Top Deals Live, and Biggest Savings
│   ├── SearchFilters.tsx  # Category, price range presets, availability, sort sidebar
│   ├── ProductCard.tsx    # Borderless product tile with rating, compare, wishlist & inline qty
│   ├── QuickViewModal.tsx # Product detail view: zoom, specs search, coupons, EMI, reviews
│   ├── CompareTray.tsx    # Floating comparison bar (up to 3 items)
│   ├── CompareModal.tsx   # Side-by-side comparison table
│   ├── CartDrawer.tsx     # Shopping cart drawer, delivery map, promo & checkout flow
│   ├── DeliveryLocationPicker.tsx # Leaflet Kathmandu Valley & All Nepal distance picker
│   ├── OrderHistoryModal.tsx      # Order history list, status timeline, cancellation & reorder
│   ├── OrderReceiptModal.tsx      # Printable order invoice & receipt modal
│   ├── OrderFulfillmentTracker.tsx # Visual 5-step order status tracker
│   ├── WishlistModal.tsx  # Saved items modal
│   ├── AuthModal.tsx      # Sign in / Sign up modal
│   ├── AdminPanel.tsx     # Admin product & media management (#admin)
│   ├── AdminOrdersTab.tsx # Admin order status transitions & order item editing
│   ├── AdminPromosTab.tsx # Promo code CRUD
│   ├── HeroBannersTab.tsx # Live storefront hero slide editor
│   ├── Footer.tsx         # Collections, customer care & newsletter footer
│   └── States.tsx         # Loading, error & empty catalog states
├── data/
│   └── products.ts        # Default catalog fixture data used by test suites
├── store/                 # Zustand state stores (cart, orders, auth, promos, reviews, compare, recent, wishlist, hero)
├── utils/
│   ├── orderFulfillment.ts # Order stage mapping & estimated ship dates
│   └── shippingDistance.ts # Haversine distance & Ring Road / Valley / Nepal fee tiers
├── format.ts              # Nepali Rupee (`Rs.`) currency formatting
├── types.ts               # Shared TypeScript interfaces & status types
├── App.tsx                # Storefront composition, filtering & modals
└── App.test.tsx           # End-to-end UI integration tests
```

## Testing & verification

Run the full check suite inside `Z:\E-commerceanti\frontend`:

```powershell
npm run typecheck
npm run test:run
npm run build
```
