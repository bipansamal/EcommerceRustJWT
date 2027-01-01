import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";
import * as adminApi from "./api/admin";
import * as authApi from "./api/auth";
import * as cartApi from "./api/cart";
import * as checkoutApi from "./api/checkout";
import * as ordersApi from "./api/orders";
import * as api from "./api/products";
import * as taxApi from "./api/tax";
import { clearTokens, setTokens } from "./api/tokens";
import { PRODUCTS } from "./data/products";
import { useAuthStore } from "./store/authStore";
import { DEFAULT_CART_NAME, useCartStore } from "./store/cartStore";
import { useCompareStore } from "./store/compareStore";
import { useOrderStore } from "./store/orderStore";
import { useRecentStore } from "./store/recentStore";
import type { CartItem, OrderStatus, PurchaseOrder } from "./types";

vi.mock("./api/products");
vi.mock("./api/auth");
vi.mock("./api/admin");
vi.mock("./api/cart");
vi.mock("./api/checkout", async () => {
  const actual = await vi.importActual<typeof import("./api/checkout")>("./api/checkout");
  return {
    ...actual,
    fetchLocationRegionsApi: vi.fn(),
    fetchLocationCitiesApi: vi.fn(),
    fetchLocationAreasApi: vi.fn(),
    fetchAddressesApi: vi.fn(),
    createAddressApi: vi.fn(),
    updateAddressApi: vi.fn(),
    deleteAddressApi: vi.fn(),
    fetchInvoiceContactApi: vi.fn(),
    updateInvoiceContactApi: vi.fn(),
    applyPromoApi: vi.fn(),
    fetchCheckoutSummaryApi: vi.fn(),
    checkoutOrderApi: vi.fn(),
  };
});
vi.mock("./api/orders");
vi.mock("./api/tax");

function renderApp() {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return render(
    <QueryClientProvider client={client}>
      <App />
    </QueryClientProvider>,
  );
}

describe("App", () => {
  let mockServerCart: CartItem[] = [];
  let mockServerOrders: PurchaseOrder[] = [];

  beforeEach(() => {
    window.localStorage.clear();
    window.history.replaceState(null, "", "/");
    clearTokens();
    mockServerCart = [];
    mockServerOrders = [];
    useOrderStore.setState({
      orders: [],
      ordersPagination: { page: 1, limit: 20, total: 0, total_pages: 0 },
      ordersLoading: false,
      ordersError: null,
      adminOrders: [],
      adminPagination: { page: 1, limit: 20, total: 0, total_pages: 0 },
      adminLoading: false,
      adminError: null,
      orderDetails: {},
      ownerEmail: null,
    });
    useCompareStore.getState().clearCompare();
    useRecentStore.setState({ recentIds: [] });
    useCartStore.setState({
      items: [],
      catalogProducts: [],
      cartName: DEFAULT_CART_NAME,
      deliveryLocation: null,
      ownerEmail: null,
      cartSyncing: false,
      cartError: null,
    });
    useAuthStore.setState({
      currentUser: null,
      isHydrating: false,
      modalOpen: false,
      modalMode: "signin",
      modalReason: null,
      pendingAction: null,
    });
    vi.clearAllMocks();
    vi.mocked(api.fetchProducts).mockResolvedValue(PRODUCTS);
    vi.mocked(api.fetchCategories).mockResolvedValue([]);
    vi.mocked(taxApi.fetchPublicTaxSettingsApi).mockResolvedValue({
      taxEnabled: false,
      defaultTaxRateId: null,
      defaultTaxRate: 13,
      priceIncludesTax: false,
    });
    vi.mocked(taxApi.fetchAdminTaxSettingsApi).mockResolvedValue({
      taxEnabled: true,
      defaultTaxRateId: "rate-vat",
      defaultTaxRate: 13,
      priceIncludesTax: false,
    });
    vi.mocked(taxApi.fetchAdminTaxRatesApi).mockResolvedValue([
      { id: "rate-vat", name: "VAT", rate: 13, isDefault: true, isActive: true },
    ]);
    vi.mocked(taxApi.updateAdminTaxSettingsApi).mockImplementation(async (input) => ({
      taxEnabled: input.tax_enabled,
      defaultTaxRateId: input.default_tax_rate_id ?? null,
      defaultTaxRate: input.default_tax_rate,
      priceIncludesTax: input.price_includes_tax,
    }));

    vi.mocked(checkoutApi.fetchLocationRegionsApi).mockRejectedValue(new Error("Offline test"));
    vi.mocked(checkoutApi.fetchAddressesApi).mockResolvedValue([]);
    vi.mocked(checkoutApi.createAddressApi).mockImplementation(async (input) => ({
      id: `addr-remote-${input.area ?? "area"}`,
      tag: input.label ?? "HOME",
      fullName: input.full_name,
      phone: input.phone_number,
      region: input.region ?? "Bagmati Province",
      city: input.city ?? "Kathmandu",
      area: input.area ?? "Kathmandu Center (New Road)",
      building: input.building_house_floor_street ?? "",
      landmark: input.colony_suburb_locality_landmark ?? "",
      addressLine: input.address_line,
      deliveryFee: 60,
      location: {
        addressId: `addr-remote-${input.area ?? "area"}`,
        label: `${input.address_line}, ${input.area ?? ""}, ${input.city ?? ""}, ${input.region ?? ""}`,
        lat: 27.7172,
        lng: 85.324,
        distanceKm: 1.5,
        deliveryFee: 60,
        fullName: input.full_name,
        phone: input.phone_number,
        region: input.region ?? "Bagmati Province",
        city: input.city ?? "Kathmandu",
        area: input.area ?? "Kathmandu Center (New Road)",
        addressLine: input.address_line,
        deliveryLabel: input.label ?? "HOME",
      },
    }));
    vi.mocked(checkoutApi.fetchInvoiceContactApi).mockResolvedValue({
      fullName: "",
      phone: "",
      email: "",
    });
    vi.mocked(checkoutApi.applyPromoApi).mockImplementation(async ({ code }) => ({
      code: code.trim().toUpperCase(),
      discountAmount: 1500,
      message: "Promo applied",
    }));
    vi.mocked(checkoutApi.fetchCheckoutSummaryApi).mockImplementation(async ({ promo_code }) => {
      const subtotal = mockServerCart.reduce((sum, item) => sum + item.price * item.quantity, 0);
      const discountAmount = promo_code ? 1500 : 0;
      const deliveryFee = 60;
      return {
        subtotalAmount: subtotal,
        taxAmount: 0,
        deliveryFee,
        discountAmount,
        totalAmount: Math.max(0, subtotal - discountAmount) + deliveryFee,
      };
    });
    vi.mocked(checkoutApi.checkoutOrderApi).mockImplementation(async ({ promo_code, notes }) => {
      const subtotal = mockServerCart.reduce((sum, i) => sum + i.price * i.quantity, 0);
      const discount = promo_code ? 1500 : 0;
      const shipping = 60;
      const created: PurchaseOrder = {
        id: `UM-${100000 + mockServerOrders.length + 1}`,
        orderNumber: `UM-${100000 + mockServerOrders.length + 1}`,
        cartName: "Order",
        items: mockServerCart.map((i, idx) => ({ ...i, itemId: `oi-${idx + 1}` })),
        subtotal,
        discount: discount > 0 ? discount : undefined,
        promoCode: promo_code,
        shipping,
        total: Math.max(0, subtotal - discount) + shipping,
        createdAt: new Date().toISOString(),
        status: "pending",
        paymentMethod: "Cash on Delivery",
        shippingAddress: "House 12, New Road, Kathmandu",
        notes,
        userEmail: useAuthStore.getState().currentUser?.email ?? "customer@example.com",
        statusHistory: [
          { id: "h-1", status: "pending", note: "Order placed via checkout", createdAt: new Date().toISOString() },
        ],
      };
      mockServerOrders = [created, ...mockServerOrders];
      mockServerCart = [];
      return created;
    });

    const cartSnapshot = () => {
      const subtotal = mockServerCart.reduce((sum, item) => sum + item.price * item.quantity, 0);
      return { items: mockServerCart.map((i) => ({ ...i })), subtotal, total: subtotal };
    };
    vi.mocked(cartApi.fetchCartApi).mockImplementation(async () => cartSnapshot());
    vi.mocked(cartApi.addCartItemApi).mockImplementation(async (productId, quantity) => {
      const catalog = useCartStore.getState().catalogProducts;
      const prod = catalog.find((p) => String(p.id) === String(productId)) ??
        PRODUCTS.find((p) => String(p.id) === String(productId)) ?? {
          ...PRODUCTS[0],
          id: productId,
        };
      const existing = mockServerCart.find((i) => String(i.id) === String(productId));
      if (existing) {
        existing.quantity += quantity;
      } else {
        mockServerCart.push({ ...prod, productId, itemId: `ci-${productId}`, quantity });
      }
      return cartSnapshot();
    });
    vi.mocked(cartApi.updateCartItemApi).mockImplementation(async (productId, quantity) => {
      mockServerCart = mockServerCart.map((i) =>
        String(i.id) === String(productId) ? { ...i, quantity } : i,
      );
      return cartSnapshot();
    });
    vi.mocked(cartApi.removeCartItemApi).mockImplementation(async (productId) => {
      mockServerCart = mockServerCart.filter((i) => String(i.id) !== String(productId));
      return cartSnapshot();
    });
    vi.mocked(cartApi.clearCartApi).mockImplementation(async () => {
      mockServerCart = [];
      return cartSnapshot();
    });

    vi.mocked(ordersApi.createOrderApi).mockImplementation(async ({ shipping_address, notes }) => {
      const subtotal = mockServerCart.reduce((sum, i) => sum + i.price * i.quantity, 0);
      const created: PurchaseOrder = {
        id: `UM-${100000 + mockServerOrders.length + 1}`,
        orderNumber: `UM-${100000 + mockServerOrders.length + 1}`,
        cartName: "Order",
        items: mockServerCart.map((i, idx) => ({ ...i, itemId: `oi-${idx + 1}` })),
        subtotal,
        shipping: 0,
        total: subtotal,
        createdAt: new Date().toISOString(),
        status: "pending",
        shippingAddress: shipping_address,
        notes,
        userEmail: useAuthStore.getState().currentUser?.email ?? "customer@example.com",
        statusHistory: [
          { id: "h-1", status: "pending", note: "Order placed", createdAt: new Date().toISOString() },
        ],
      };
      mockServerOrders = [created, ...mockServerOrders];
      mockServerCart = [];
      return created;
    });
    vi.mocked(ordersApi.fetchOrdersApi).mockImplementation(async (params) => {
      const list = params?.status
        ? mockServerOrders.filter((o) => o.status === params.status)
        : mockServerOrders;
      return {
        orders: list,
        pagination: { page: 1, limit: 20, total: list.length, total_pages: list.length > 0 ? 1 : 0 },
      };
    });
    vi.mocked(ordersApi.fetchOrderDetailApi).mockImplementation(async (orderId) => {
      const found = mockServerOrders.find((o) => o.id === orderId);
      if (!found) throw new Error("Order not found");
      return found;
    });
    vi.mocked(ordersApi.cancelOrderApi).mockImplementation(async (orderId) => {
      mockServerOrders = mockServerOrders.map((o) =>
        o.id === orderId ? { ...o, status: "cancelled" as OrderStatus } : o,
      );
      return mockServerOrders.find((o) => o.id === orderId)!;
    });
    vi.mocked(ordersApi.fetchAdminOrdersApi).mockImplementation(async (params) => {
      const list = params?.status
        ? mockServerOrders.filter((o) => o.status === params.status)
        : mockServerOrders;
      return {
        orders: list,
        pagination: { page: 1, limit: 20, total: list.length, total_pages: list.length > 0 ? 1 : 0 },
      };
    });
    vi.mocked(ordersApi.fetchAdminOrderDetailApi).mockImplementation(async (orderId) => {
      const found = mockServerOrders.find((o) => o.id === orderId);
      if (!found) throw new Error("Order not found");
      return found;
    });
    vi.mocked(ordersApi.updateAdminOrderStatusApi).mockImplementation(
      async (orderId, { status, note }) => {
        mockServerOrders = mockServerOrders.map((o) =>
          o.id === orderId
            ? {
                ...o,
                status,
                statusHistory: [
                  ...(o.statusHistory ?? []),
                  { id: `h-${Date.now()}`, status, note: note ?? null, createdAt: new Date().toISOString() },
                ],
              }
            : o,
        );
        return mockServerOrders.find((o) => o.id === orderId)!;
      },
    );
    vi.mocked(ordersApi.updateAdminOrderItemApi).mockImplementation(
      async (orderId, itemId, quantity) => {
        mockServerOrders = mockServerOrders.map((o) => {
          if (o.id !== orderId) return o;
          const nextItems = o.items.map((item) =>
            String(item.itemId ?? item.id) === String(itemId) ? { ...item, quantity } : item,
          );
          const subtotal = nextItems.reduce((sum, item) => sum + item.price * item.quantity, 0);
          return { ...o, items: nextItems, subtotal, total: subtotal + o.shipping };
        });
        return mockServerOrders.find((o) => o.id === orderId)!;
      },
    );
  });

  it("shows a loading state and then the product cards", async () => {
    renderApp();
    expect(screen.getByText(/loading products/i)).toBeInTheDocument();
    expect(await screen.findAllByRole("article")).toHaveLength(PRODUCTS.length);
  });

  it("shows an error state and can retry", async () => {
    vi.mocked(api.fetchProducts).mockRejectedValueOnce(new Error("Service down"));
    const user = userEvent.setup();
    renderApp();

    expect(await screen.findByRole("alert")).toHaveTextContent("Service down");
    await user.click(screen.getByRole("button", { name: /try again/i }));
    expect(await screen.findAllByRole("article")).toHaveLength(PRODUCTS.length);
  });

  it("shows an empty state when there are no products", async () => {
    vi.mocked(api.fetchProducts).mockResolvedValue([]);
    renderApp();
    expect(await screen.findByText(/no products available/i)).toBeInTheDocument();
  });

  it("filters by search text and shows an empty result state", async () => {
    const user = userEvent.setup();
    renderApp();
    await screen.findAllByRole("article");

    await user.type(screen.getByLabelText(/search products/i), "headphones");
    expect(screen.getAllByRole("article")).toHaveLength(1);

    await user.clear(screen.getByLabelText(/search products/i));
    await user.type(screen.getByLabelText(/search products/i), "zzzz");
    expect(screen.getByText(/no products match/i)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: /clear filters/i }));
    expect(screen.getAllByRole("article")).toHaveLength(PRODUCTS.length);
  });

  it("filters by category", async () => {
    const user = userEvent.setup();
    renderApp();
    await screen.findAllByRole("article");

    await user.selectOptions(screen.getByLabelText(/category/i), "Home");
    expect(screen.getAllByRole("article")).toHaveLength(2);
  });

  it("allows guests to add to cart, view cart, change quantity and remove items", async () => {
    const user = userEvent.setup();
    renderApp();
    await screen.findAllByRole("article");

    await user.click(screen.getByRole("button", { name: /add wireless headphones to cart/i }));
    await user.click(screen.getByRole("button", { name: /add wireless headphones to cart/i }));
    expect(screen.getByRole("button", { name: /^cart, 2 items/i })).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: /^cart, 2 items/i }));
    const cart = screen.getByRole("complementary", { name: /shopping cart/i });
    expect(within(cart).getByLabelText(/^quantity of wireless headphones$/i)).toHaveTextContent("2");
    expect(within(cart).getByTestId("cart-total")).toHaveTextContent("Rs. 15,998");
    expect(within(cart).getByRole("button", { name: /sign in to buy/i })).toBeInTheDocument();

    await user.click(within(cart).getByRole("button", { name: /decrease quantity of wireless headphones/i }));
    expect(within(cart).getByLabelText(/^quantity of wireless headphones$/i)).toHaveTextContent("1");

    await user.click(within(cart).getByRole("button", { name: /remove wireless headphones/i }));
    expect(within(cart).getByText(/your cart is empty/i)).toBeInTheDocument();
  });

  it("requires sign in or sign up to buy, preserves guest cart items, and allows checkout", async () => {
    vi.mocked(authApi.registerApi).mockImplementationOnce(async () => {
      setTokens("jordan-acc", "jordan-ref");
      return {
        id: "usr-99",
        name: "Jordan Vale",
        email: "jordan@example.com",
        role: "customer",
      };
    });

    const user = userEvent.setup();
    renderApp();
    await screen.findAllByRole("article");

    // Add item as guest and open cart
    await user.click(screen.getByRole("button", { name: /add wireless headphones to cart/i }));
    await user.click(screen.getByRole("button", { name: /^cart, 1 item/i }));

    const cart = screen.getByRole("complementary", { name: /shopping cart/i });
    await user.click(within(cart).getByRole("button", { name: /sign in to buy/i }));

    // Auth modal opens; sign up as a new user
    const dialog = screen.getByRole("dialog");
    expect(within(dialog).getByText(/complete your purchase/i)).toBeInTheDocument();

    await user.click(within(dialog).getByRole("tab", { name: /sign up/i }));
    await user.type(within(dialog).getByLabelText(/full name/i), "Jordan Vale");
    await user.type(within(dialog).getByLabelText(/email address/i), "jordan@example.com");
    await user.type(within(dialog).getByLabelText(/^password$/i), "secret123");
    await user.type(within(dialog).getByLabelText(/confirm password/i), "secret123");
    await user.click(within(dialog).getByRole("button", { name: /create account & continue/i }));

    expect(authApi.registerApi).toHaveBeenCalledWith({
      name: "Jordan Vale",
      email: "jordan@example.com",
      password: "secret123",
    });

    // Guest cart item is preserved; require choosing delivery region/city/area before buying
    const unlockedCart = screen.getByRole("complementary", { name: /shopping cart/i });
    expect(within(unlockedCart).getByText("Wireless Headphones")).toBeInTheDocument();
    await user.click(within(unlockedCart).getByRole("button", { name: /proceed to pay/i }));
    expect(
      within(unlockedCart).getByText(/choose your delivery region, city, and area before buying/i),
    ).toBeInTheDocument();

    // Select Bagmati Province -> Kathmandu -> Kathmandu Center (New Road) and verify fee
    await user.selectOptions(within(unlockedCart).getByLabelText(/^region$/i), "Bagmati Province");
    await user.selectOptions(within(unlockedCart).getByLabelText(/^city$/i), "Kathmandu");
    await user.selectOptions(within(unlockedCart).getByLabelText(/^area$/i), "Kathmandu Center (New Road)");
    expect(within(unlockedCart).getByText(/delivery fee: rs\. 60/i)).toBeInTheDocument();

    await user.click(within(unlockedCart).getByRole("button", { name: /proceed to pay/i }));

    expect(await within(unlockedCart).findByText(/order confirmed/i)).toBeInTheDocument();

    // Open Purchase History directly from confirmation card and test Buy again
    await user.click(within(unlockedCart).getByRole("button", { name: /view order history/i }));
    const historyDialog = await screen.findByRole("dialog", { name: /purchase history/i });
    expect(await within(historyDialog).findByText("Wireless Headphones")).toBeInTheDocument();
    expect(within(historyDialog).getByText(/active spend/i)).toBeInTheDocument();

    await user.click(within(historyDialog).getByRole("button", { name: /buy all again/i }));
    expect(screen.getByRole("button", { name: /^cart, 1 item/i })).toBeInTheDocument();
  }, 15000);

  it("closes the cart with Escape and returns focus to the cart button", async () => {
    const user = userEvent.setup();
    renderApp();
    await screen.findAllByRole("article");

    const cartButton = screen.getByRole("button", { name: /^cart, 0 items/i });
    await user.click(cartButton);
    expect(screen.getByRole("complementary", { name: /shopping cart/i })).toBeInTheDocument();

    await user.keyboard("{Escape}");
    expect(screen.queryByRole("complementary", { name: /shopping cart/i })).not.toBeInTheDocument();
    expect(cartButton).toHaveFocus();
  });

  it("requires sign in again to buy after signing out", async () => {
    setTokens("acc-1", "ref-1");
    const demoUser = {
      id: "usr-1",
      name: "Aarav Gurung",
      email: "demo@urbanmarket.store",
      role: "customer",
    };
    vi.mocked(authApi.loginApi).mockResolvedValueOnce(demoUser);
    vi.mocked(authApi.getProfileApi).mockResolvedValueOnce(demoUser);
    await useAuthStore.getState().signIn({
      email: "demo@urbanmarket.store",
      password: "password123",
    });
    const user = userEvent.setup();
    renderApp();
    await screen.findAllByRole("article");

    await user.click(await screen.findByRole("button", { name: /sign out/i }));
    await user.click(screen.getByRole("button", { name: /add wireless headphones to cart/i }));
    await user.click(screen.getByRole("button", { name: /^cart, 1 item/i }));

    const cart = screen.getByRole("complementary", { name: /shopping cart/i });
    expect(within(cart).getByRole("button", { name: /sign in to buy/i })).toBeInTheDocument();
  });

  it("shows Admin Panel button for admin users, loads dashboard metrics & products, and switches tabs", async () => {
    setTokens("admin-acc", "admin-ref");
    const adminUser = {
      id: "usr-admin",
      name: "Admin User",
      email: "admin@urbanmarket.store",
      role: "admin",
    };
    vi.mocked(authApi.getProfileApi).mockResolvedValueOnce(adminUser);
    vi.mocked(adminApi.fetchAdminDashboard).mockResolvedValue({
      message: "Welcome",
      admin: adminUser,
      stats: {
        total_users: 14,
        total_products: 9,
        active_products: 8,
        low_stock_products: 2,
      },
    });
    vi.mocked(adminApi.fetchAdminProductsPage).mockResolvedValue({
      products: PRODUCTS,
      pagination: { page: 1, limit: 12, total: PRODUCTS.length, total_pages: 1 },
    });
    vi.mocked(adminApi.fetchAdminImages).mockResolvedValue([
      {
        id: "img-1",
        filename: "headphones.jpg",
        content_type: "image/jpeg",
        size_bytes: 24576,
        image_url: "/uploads/img-1",
        uploaded_by: "usr-admin",
        created_at: "2026-12-25T00:00:00Z",
      },
    ]);
    vi.mocked(adminApi.createAdminProduct).mockResolvedValueOnce({
      id: "prod-new",
      name: "Ceramic Mug",
      description: "Matte stoneware mug",
      price: 1200,
      stock: 15,
      category: "Home",
      image: "/uploads/img-1",
      isActive: true,
    });

    useAuthStore.setState({ currentUser: adminUser });

    const user = userEvent.setup();
    renderApp();
    await screen.findAllByRole("article");

    await user.click(screen.getByRole("button", { name: /^admin panel$/i }));
    expect(await screen.findByText(/store management dashboard/i)).toBeInTheDocument();
    expect(await screen.findByText("14")).toBeInTheDocument();

    // Open New Product dialog and submit with CG Digital style details
    await user.click(screen.getByRole("button", { name: /\+ new product/i }));
    const dialog = screen.getByRole("dialog", { name: /create new product/i });
    await user.type(within(dialog).getByLabelText(/product name/i), "Ceramic Mug");
    await user.type(within(dialog).getByLabelText(/price/i), "1200");
    await user.type(within(dialog).getByLabelText(/category/i), "Home");
    await user.type(within(dialog).getByLabelText(/brand/i), "UrbanCraft");
    await user.type(within(dialog).getByLabelText(/highlight 1/i), "Microwave safe glaze");
    await user.type(within(dialog).getByLabelText(/specification 1 label/i), "Capacity");
    await user.type(within(dialog).getByLabelText(/specification 1 value/i), "350 ml");
    await user.type(within(dialog).getByLabelText(/warranty coverage/i), "6 Months Replacement");
    await user.click(within(dialog).getByRole("button", { name: /create product/i }));

    expect(adminApi.createAdminProduct).toHaveBeenCalledWith(
      expect.objectContaining({
        name: "Ceramic Mug",
        price: 1200,
        category: "Home",
        description: expect.stringContaining("[Brand]\nUrbanCraft"),
      }),
    );
    expect(adminApi.createAdminProduct).toHaveBeenCalledWith(
      expect.objectContaining({
        description: expect.stringContaining("Capacity: 350 ml"),
      }),
    );

    // Switch to Media Library tab
    await user.click(screen.getByRole("tab", { name: /media library/i }));
    expect(await screen.findByText("headphones.jpg")).toBeInTheDocument();

    // Switch back to Products, ensure no outer stock controls exist, and update stock inside Edit + #admin hash persistence
    await user.click(screen.getByRole("tab", { name: /manage products/i }));
    expect(window.location.hash).toBe("#admin");

    expect(screen.queryByRole("button", { name: /increase stock/i })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /decrease stock/i })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /edit stock/i })).not.toBeInTheDocument();

    vi.mocked(adminApi.updateAdminProduct).mockResolvedValueOnce({
      ...PRODUCTS[0],
      stock: 12,
    });
    const editButtons = await screen.findAllByRole("button", { name: /^edit$/i });
    await user.click(editButtons[0]);
    const editDialog = screen.getByRole("dialog", { name: /edit product/i });
    const stockInput = within(editDialog).getByLabelText(/stock quantity/i);
    await user.clear(stockInput);
    await user.type(stockInput, "12");
    await user.click(within(editDialog).getByRole("button", { name: /save changes/i }));
    expect(adminApi.updateAdminProduct).toHaveBeenCalledWith(
      PRODUCTS[0].id,
      expect.objectContaining({ stock: 12 }),
    );

    // Import CSV file
    vi.mocked(adminApi.parseProductsCsv).mockReturnValueOnce({
      rows: [
        {
          name: "Travel Pouch",
          price: 1499,
          stock: 10,
          category: "Accessories",
          is_active: true,
        },
      ],
      errors: [],
    });
    vi.mocked(adminApi.createAdminProduct).mockResolvedValueOnce({
      id: "prod-csv",
      name: "Travel Pouch",
      description: "",
      price: 1499,
      stock: 10,
      category: "Accessories",
      image: "https://example.com/pouch.jpg",
      isActive: true,
    });
    const csvFile = new File(
      ["Name,Category,Price (Rs.),Stock\nTravel Pouch,Accessories,1499,10"],
      "products.csv",
      { type: "text/csv" },
    );
    Object.defineProperty(csvFile, "text", {
      value: () => Promise.resolve("Name,Category,Price (Rs.),Stock\nTravel Pouch,Accessories,1499,10"),
    });
    await user.upload(screen.getByLabelText(/import products csv/i), csvFile);
    expect(await screen.findByText(/csv import complete: 1 created/i)).toBeInTheDocument();

    // Return to Storefront clears #admin hash
    await user.click(screen.getByRole("button", { name: /back to storefront/i }));
    expect(window.location.hash).toBe("");
    expect(screen.getByRole("heading", { name: /our products/i })).toBeInTheDocument();
  }, 15000);

  it("stays in Admin Panel on page reload when #admin hash is present", async () => {
    window.history.replaceState(null, "", "/#admin");
    setTokens("admin-acc", "admin-ref");
    const adminUser = {
      id: "usr-admin",
      name: "Admin User",
      email: "admin@urbanmarket.store",
      role: "admin",
    };
    vi.mocked(authApi.getProfileApi).mockResolvedValueOnce(adminUser);
    vi.mocked(adminApi.fetchAdminDashboard).mockResolvedValueOnce({
      message: "Welcome",
      admin: adminUser,
      stats: { total_users: 2, total_products: 0, active_products: 0, low_stock_products: 0 },
    });
    vi.mocked(adminApi.fetchAdminProductsPage).mockResolvedValueOnce({
      products: [],
      pagination: { page: 1, limit: 12, total: 0, total_pages: 0 },
    });
    useAuthStore.setState({ currentUser: adminUser });

    renderApp();
    expect(await screen.findByText(/store management dashboard/i)).toBeInTheDocument();
  });

  it("allows naming the cart and displays the custom name in the header and drawer", async () => {
    const user = userEvent.setup();
    renderApp();
    await screen.findAllByRole("article");

    await user.click(screen.getByRole("button", { name: /^cart, 0 items/i }));
    const cart = screen.getByRole("complementary", { name: /shopping cart/i });

    await user.click(within(cart).getByRole("button", { name: /rename/i }));
    const input = within(cart).getByLabelText(/cart name/i);
    await user.clear(input);
    await user.type(input, "Desk Setup");
    await user.click(within(cart).getByRole("button", { name: /save/i }));

    expect(within(cart).getByRole("heading", { name: /desk setup/i })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /^cart, 0 items/i })).toHaveTextContent("Desk Setup");
  });

  it("navigates hero discount slides with next and previous arrows", async () => {
    const user = userEvent.setup();
    renderApp();
    await screen.findAllByRole("article");

    expect(screen.getByText(/save up to 25%/i)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: /next slide/i }));
    expect(screen.getByText(/workspace essentials/i)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: /previous slide/i }));
    expect(screen.getByText(/save up to 25%/i)).toBeInTheDocument();
  });

  it("caps quantities at available stock and marks items out of stock after purchase", async () => {
    let speakerStock = 3;
    const buildSpeaker = () => ({
      ...PRODUCTS[0],
      id: 301,
      name: "Bluetooth Tower Speaker",
      price: 11499,
      stock: speakerStock,
      sku: "TVAU-003",
    });

    const buyer = { id: "u1", name: "Arya", email: "arya@example.com", role: "user" };
    setTokens("buyer-acc", "buyer-ref");
    vi.mocked(authApi.getProfileApi).mockResolvedValueOnce(buyer);
    vi.mocked(api.fetchProducts).mockImplementation(async () => [buildSpeaker()]);
    vi.mocked(ordersApi.createOrderApi).mockImplementationOnce(async ({ shipping_address, notes }) => {
      speakerStock = 0;
      const created: PurchaseOrder = {
        id: "UM-301001",
        orderNumber: "UM-301001",
        cartName: "Order",
        items: [{ ...buildSpeaker(), stock: 3, quantity: 3 }],
        subtotal: 11499 * 3,
        shipping: 0,
        total: 11499 * 3,
        createdAt: new Date().toISOString(),
        status: "pending",
        shippingAddress: shipping_address,
        notes,
        userEmail: buyer.email,
      };
      mockServerOrders = [created, ...mockServerOrders];
      mockServerCart = [];
      return created;
    });
    useAuthStore.setState({ currentUser: buyer });

    const user = userEvent.setup();
    renderApp();

    const addBtn = await screen.findByRole("button", {
      name: /add bluetooth tower speaker to cart/i,
    });
    await user.click(addBtn);
    await user.click(addBtn);
    await user.click(addBtn);

    expect(addBtn).toBeDisabled();
    expect(addBtn).toHaveTextContent(/max in cart \(3\/3\)/i);

    await user.click(screen.getByRole("button", { name: /^cart, 3 items/i }));
    const cart = screen.getByRole("complementary", { name: /shopping cart/i });
    const increaseBtn = within(cart).getByRole("button", {
      name: /increase quantity of bluetooth tower speaker/i,
    });
    expect(increaseBtn).toBeDisabled();

    await user.selectOptions(within(cart).getByLabelText(/^region$/i), "Gandaki Province");
    await user.selectOptions(within(cart).getByLabelText(/^city$/i), "Pokhara");
    await user.selectOptions(within(cart).getByLabelText(/^area$/i), "Lakeside (Baidam)");
    expect(within(cart).getByText(/delivery to lakeside/i)).toBeInTheDocument();

    await user.click(within(cart).getByRole("button", { name: /proceed to pay/i }));
    expect(await within(cart).findByText(/order confirmed/i)).toBeInTheDocument();
    expect(within(cart).getByText(/scheduled ship date/i)).toBeInTheDocument();
    expect(
      within(cart).getByRole("list", { name: /order fulfillment timeline/i }),
    ).toBeInTheDocument();
    expect(within(cart).getByText(/processing/i)).toBeInTheDocument();

    await user.click(within(cart).getByRole("button", { name: /view order history/i }));
    const historyDialog = await screen.findByRole("dialog", { name: /purchase history/i });
    expect(await within(historyDialog).findByText(/stage: pending/i)).toBeInTheDocument();
    expect(within(historyDialog).getByText(/ships:/i)).toBeInTheDocument();
    await user.click(within(historyDialog).getByRole("button", { name: /close purchase history/i }));

    const refreshedBtn = await screen.findByRole("button", {
      name: /add bluetooth tower speaker to cart/i,
    });
    expect(refreshedBtn).toBeDisabled();
    expect(refreshedBtn).toHaveTextContent(/out of stock/i);
  });

  it("allows admins to confirm, advance through processing and shipped to delivered, or edit items", async () => {
    mockServerOrders = [
      {
        id: "UM-555001",
        orderNumber: "UM-555001",
        cartName: "Order",
        items: [{ ...PRODUCTS[0], itemId: "item-1", productId: PRODUCTS[0].id, quantity: 1 }],
        subtotal: PRODUCTS[0].price,
        shipping: 60,
        total: PRODUCTS[0].price + 60,
        createdAt: new Date().toISOString(),
        status: "pending",
        shippingAddress: "Lalitpur (Patan)",
        userEmail: "buyer@example.com",
      },
    ];

    setTokens("admin-acc", "admin-ref");
    const adminUser = {
      id: "usr-admin",
      name: "Admin User",
      email: "admin@urbanmarket.store",
      role: "admin",
    };
    vi.mocked(authApi.getProfileApi).mockResolvedValueOnce(adminUser);
    vi.mocked(adminApi.fetchAdminDashboard).mockResolvedValue({
      message: "Welcome",
      admin: adminUser,
      stats: { total_users: 2, total_products: 0, active_products: 0, low_stock_products: 0 },
    });
    vi.mocked(adminApi.fetchAdminProductsPage).mockResolvedValue({
      products: [],
      pagination: { page: 1, limit: 12, total: 0, total_pages: 0 },
    });
    useAuthStore.setState({ currentUser: adminUser });

    const user = userEvent.setup();
    renderApp();
    await screen.findAllByRole("article");

    await user.click(screen.getByRole("button", { name: /admin panel/i }));
    await user.click(await screen.findByRole("tab", { name: /orders/i }));

    expect(await screen.findByText("UM-555001")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: /confirm order/i }));
    expect(await screen.findByText(/stage: confirmed/i)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: /start processing/i }));
    expect(await screen.findByText(/stage: processing/i)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: /mark as shipped/i }));
    expect(await screen.findByText(/stage: shipped/i)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: /mark as delivered/i }));
    expect(await screen.findByText(/stage: delivered/i)).toBeInTheDocument();
  });

  it("filters by price range & stock, checks out with delivery info & payment method, and opens receipt", async () => {
    const inStockExpensive = {
      ...PRODUCTS[0],
      id: 901,
      name: "Studio Monitor",
      price: 15000,
      stock: 5,
    };
    const outOfStockCheap = {
      ...PRODUCTS[1],
      id: 902,
      name: "Desk Pad",
      price: 900,
      stock: 0,
    };
    vi.mocked(api.fetchProducts).mockResolvedValue([inStockExpensive, outOfStockCheap]);

    const buyer = { id: "u2", name: "Sita", email: "sita@example.com", role: "user" };
    setTokens("sita-acc", "sita-ref");
    vi.mocked(authApi.getProfileApi).mockResolvedValueOnce(buyer);
    useAuthStore.setState({ currentUser: buyer });

    const user = userEvent.setup();
    renderApp();
    await screen.findAllByRole("article");

    // Price filter & In-stock filter
    await user.type(screen.getByLabelText(/minimum price/i), "5000");
    expect(screen.getByRole("heading", { name: "Studio Monitor" })).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "Desk Pad" })).not.toBeInTheDocument();

    await user.clear(screen.getByLabelText(/minimum price/i));
    await user.click(screen.getByLabelText(/in stock only/i));
    expect(screen.getByRole("heading", { name: "Studio Monitor" })).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "Desk Pad" })).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: /^reset$/i }));

    // Add Studio Monitor to cart and proceed to checkout
    await user.click(screen.getByRole("button", { name: /add studio monitor to cart/i }));

    // Checkout with Daraz-style Delivery Information, backend promo code, COD, and receipt
    await user.click(screen.getByRole("button", { name: /^cart, 1 item/i }));
    const cart = screen.getByRole("complementary", { name: /shopping cart/i });
    const phoneInput = within(cart).getByLabelText(/phone number/i) as HTMLInputElement;
    await user.type(phoneInput, "dfde9841000000");
    expect(phoneInput.value).toBe("9841000000");
    await user.selectOptions(within(cart).getByLabelText(/^region$/i), "Bagmati Province");
    await user.selectOptions(within(cart).getByLabelText(/^city$/i), "Kathmandu");
    await user.selectOptions(within(cart).getByLabelText(/^area$/i), "Kathmandu Center (New Road)");
    await user.type(within(cart).getByLabelText(/^address$/i), "House 12, New Road");
    await user.click(within(cart).getByRole("radio", { name: /office/i }));
    await user.click(within(cart).getByRole("button", { name: /^save$/i }));

    await user.type(within(cart).getByLabelText(/promo code/i), "SAVE10");
    await user.click(within(cart).getByRole("button", { name: /^apply$/i }));
    expect(await within(cart).findByText(/promo applied: -rs\. 1,500/i)).toBeInTheDocument();

    expect(within(cart).getByRole("radio", { name: /cash on delivery/i })).toBeInTheDocument();
    expect(within(cart).getByRole("radio", { name: /esewa digital wallet/i })).toBeInTheDocument();
    expect(within(cart).queryByRole("radio", { name: /khalti/i })).not.toBeInTheDocument();
    await user.click(within(cart).getByRole("button", { name: /proceed to pay/i }));

    expect(await within(cart).findByText(/order confirmed/i)).toBeInTheDocument();
    const receiptDialog = await screen.findByRole("dialog", { name: /order um-/i });
    expect(within(receiptDialog).getByText(/cash on delivery/i)).toBeInTheDocument();
    expect(within(receiptDialog).getByText(/9841000000/)).toBeInTheDocument();
    await user.click(within(receiptDialog).getByRole("button", { name: /close receipt/i }));
    await user.click(within(cart).getByRole("button", { name: /view receipt/i }));
    expect(screen.getByRole("dialog", { name: /order um-/i })).toBeInTheDocument();
  });

  it("allows admins to view order revenue KPIs and manage tax settings", async () => {
    mockServerOrders = [
      {
        id: "UM-888001",
        orderNumber: "UM-888001",
        cartName: "Buyer Bag",
        items: [{ ...PRODUCTS[0], quantity: 1 }],
        subtotal: 7999,
        shipping: 60,
        total: 8059,
        createdAt: new Date().toISOString(),
        status: "confirmed",
        userEmail: "buyer@example.com",
      },
    ];

    setTokens("admin-acc", "admin-ref");
    const adminUser = {
      id: "usr-admin",
      name: "Admin User",
      email: "admin@urbanmarket.store",
      role: "admin",
    };
    vi.mocked(authApi.getProfileApi).mockResolvedValueOnce(adminUser);
    vi.mocked(adminApi.fetchAdminDashboard).mockResolvedValue({
      message: "Welcome",
      admin: adminUser,
      stats: { total_users: 2, total_products: 0, active_products: 0, low_stock_products: 0 },
    });
    vi.mocked(adminApi.fetchAdminProductsPage).mockResolvedValue({
      products: [],
      pagination: { page: 1, limit: 12, total: 0, total_pages: 0 },
    });
    useAuthStore.setState({ currentUser: adminUser });

    const user = userEvent.setup();
    renderApp();
    await screen.findAllByRole("article");

    await user.click(screen.getByRole("button", { name: /admin panel/i }));
    await user.click(await screen.findByRole("tab", { name: /orders/i }));
    expect(await screen.findByText(/orders revenue/i)).toBeInTheDocument();
    expect(await screen.findByText("Rs. 8,059")).toBeInTheDocument();

    await user.click(screen.getByRole("tab", { name: /tax settings/i }));
    expect(await screen.findByText(/global tax settings/i)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: /save global settings/i }));
    expect(taxApi.updateAdminTaxSettingsApi).toHaveBeenCalledTimes(1);
  });

  it("shows clickable product and category options while typing in the search bar", async () => {
    const user = userEvent.setup();
    renderApp();
    await screen.findAllByRole("article");

    const searchInput = screen.getByLabelText(/search products/i);
    await user.type(searchInput, "wireless");

    const suggestions = screen.getByRole("listbox", { name: /search suggestions/i });
    const optionBtn = within(suggestions).getByRole("button", {
      name: /wireless headphones/i,
    });
    expect(optionBtn).toBeInTheDocument();

    await user.click(optionBtn);
    const dialog = screen.getByRole("dialog");
    expect(within(dialog).getByRole("heading", { name: "Wireless Headphones" })).toBeInTheDocument();
  });

  it("supports the CG Digital product detail view tabs, spec filter, and Buy now", async () => {
    vi.mocked(api.fetchProducts).mockResolvedValue([
      {
        ...PRODUCTS[0],
        brand: "CG Digital",
        highlights: ["Active noise canceling", "30-hour battery life"],
        specs: ["Driver: 40mm Beryllium", "Battery: 30 Hours", "Charging: USB-C Fast Charge"],
        warranty: "1 Year Brand Warranty",
        deliveryInfo: "Free delivery inside Kathmandu Valley",
      },
      PRODUCTS[1],
    ]);

    const user = userEvent.setup();
    renderApp();
    await screen.findAllByRole("article");

    const card = screen
      .getAllByRole("article")
      .find((el) => within(el).queryByRole("heading", { name: "Wireless Headphones" }));
    expect(card).toBeDefined();
    await user.click(within(card!).getByRole("button", { name: /quick view wireless headphones/i }));

    const dialog = screen.getByRole("dialog");
    expect(within(dialog).getByText("At a glance")).toBeInTheDocument();
    expect(within(dialog).getAllByText("40mm Beryllium").length).toBeGreaterThan(0);
    expect(within(dialog).getAllByText("1 Year Brand Warranty").length).toBeGreaterThan(0);
    expect(within(dialog).getByText("You might also like")).toBeInTheDocument();

    const specInput = within(dialog).getByLabelText("Find a specification");
    await user.type(specInput, "Charging");
    expect(within(dialog).getAllByText("USB-C Fast Charge").length).toBeGreaterThan(0);

    await user.click(within(dialog).getByRole("button", { name: /^Buy now$/i }));
    const cartDrawer = await screen.findByLabelText(/shopping cart/i);
    expect(within(cartDrawer).getByText("Wireless Headphones")).toBeInTheDocument();
  });

  it("supports side-by-side product comparison, pre-purchase shipping check, and recently viewed", async () => {
    const user = userEvent.setup();
    renderApp();
    await screen.findAllByRole("article");

    // Add two products to Compare tray and open Side-by-Side Comparison modal
    await user.click(screen.getByRole("button", { name: /compare wireless headphones/i }));
    await user.click(screen.getByRole("button", { name: /compare bluetooth tower speaker/i }));
    const tray = screen.getByRole("complementary", { name: /product comparison tray/i });
    await user.click(within(tray).getByRole("button", { name: /compare 2 items/i }));

    const compareDialog = screen.getByRole("dialog", { name: /side-by-side comparison/i });
    expect(within(compareDialog).getByText("Best value")).toBeInTheDocument();
    await user.click(within(compareDialog).getByRole("button", { name: /close comparison/i }));

    // Open product detail, check pre-purchase delivery fee, close and see Recently viewed shelf
    const cards = screen.getAllByRole("article");
    const targetCard = cards.find((el) =>
      within(el).queryByRole("heading", { name: "Wireless Headphones" }),
    );
    await user.click(within(targetCard!).getByRole("button", { name: /quick view wireless headphones/i }));

    const pdp = screen.getByRole("dialog");
    await user.click(within(pdp).getByRole("button", { name: /^Pokhara$/i }));
    expect(within(pdp).getByText(/est\. rs\./i)).toBeInTheDocument();
    await user.click(within(pdp).getByRole("button", { name: /close quick view/i }));

    const recentSection = screen.getByRole("region", { name: /recently viewed products/i });
    expect(within(recentSection).getByText("Wireless Headphones")).toBeInTheDocument();
  });
});
