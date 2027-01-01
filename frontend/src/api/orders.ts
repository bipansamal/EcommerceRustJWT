import type {
  CartItem,
  OrderStatus,
  OrderStatusHistoryEntry,
  PaymentMethod,
  PurchaseOrder,
} from "../types";
import type { PaginationMeta } from "./admin";
import { apiFetch } from "./client";
import { resolveImageUrl } from "./products";

interface RawOrderItem {
  id?: number | string;
  item_id?: number | string;
  product_id?: number | string;
  product_name?: string;
  name?: string;
  unit_price?: number | string;
  price?: number | string;
  quantity?: number | string;
  line_total?: number | string;
  image_url?: string | null;
  image?: string | null;
  category?: string | null;
  sku?: string | null;
  stock?: number | string | null;
  tax_enabled?: boolean | null;
  tax_name?: string | null;
  tax_rate?: number | string | null;
  price_includes_tax?: boolean | null;
  subtotal?: number | string | null;
  tax_amount?: number | string | null;
}

interface RawStatusHistoryEntry {
  id?: string;
  status?: string;
  new_status?: string;
  old_status?: string | null;
  note?: string | null;
  changed_by?: string | null;
  created_at?: string;
  createdAt?: string;
}

interface RawOrder {
  id: number | string;
  order_number?: string;
  user_id?: string;
  user_name?: string | null;
  user_email?: string | null;
  userEmail?: string | null;
  user?: {
    id?: string;
    name?: string | null;
    email?: string | null;
  } | null;
  status?: string;
  payment_method?: string | null;
  shipping_address?: string | null;
  shippingAddress?: string | null;
  notes?: string | null;
  subtotal?: number | string;
  subtotal_amount?: number | string | null;
  tax_amount?: number | string | null;
  delivery_fee?: number | string | null;
  shipping_fee?: number | string | null;
  shipping?: number | string | null;
  discount?: number | string | null;
  discount_amount?: number | string | null;
  promo_code?: string | null;
  total?: number | string;
  total_amount?: number | string | null;
  created_at?: string;
  createdAt?: string;
  updated_at?: string;
  updatedAt?: string;
  items?: RawOrderItem[] | null;
  status_history?: RawStatusHistoryEntry[] | null;
  history?: RawStatusHistoryEntry[] | null;
}

export interface CreateOrderInput {
  shipping_address: string;
  notes?: string;
}

export interface OrderListQuery {
  page?: number;
  limit?: number;
  status?: OrderStatus;
}

export interface AdminOrderListQuery extends OrderListQuery {
  user_id?: string;
}

export interface PaginatedOrdersResult {
  orders: PurchaseOrder[];
  pagination: PaginationMeta;
}

const VALID_STATUSES = new Set<OrderStatus>([
  "pending",
  "confirmed",
  "processing",
  "shipped",
  "delivered",
  "cancelled",
]);

function normalizeOrderStatus(raw?: string): OrderStatus {
  const lower = (raw ?? "pending").trim().toLowerCase() as OrderStatus;
  return VALID_STATUSES.has(lower) ? lower : "pending";
}

const itemFallbackSvg = (label: string): string =>
  `data:image/svg+xml;utf8,${encodeURIComponent(
    `<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 600 450'>
      <rect width='100%' height='100%' fill='#F4F7FB'/>
      <text x='50%' y='50%' dominant-baseline='middle' text-anchor='middle'
        font-family='sans-serif' font-size='22' font-weight='600' fill='#12233a'>${label}</text>
    </svg>`,
  )}`;

function normalizeOrderItem(raw: RawOrderItem): CartItem {
  const name = String(raw.product_name ?? raw.name ?? "Ordered Item");
  const price = Number(raw.unit_price ?? raw.price ?? 0);
  const productId = raw.product_id ?? raw.id ?? "";
  const resolved = resolveImageUrl(raw.image_url ?? raw.image);
  const fallback = itemFallbackSvg(name);
  const rawStock = raw.stock;
  const stock =
    rawStock !== undefined && rawStock !== null && Number.isFinite(Number(rawStock))
      ? Number(rawStock)
      : undefined;

  const itemSubtotal =
    raw.subtotal !== undefined && raw.subtotal !== null && Number.isFinite(Number(raw.subtotal))
      ? Number(raw.subtotal)
      : undefined;
  const taxRate =
    raw.tax_rate !== undefined && raw.tax_rate !== null && Number.isFinite(Number(raw.tax_rate))
      ? Number(raw.tax_rate)
      : undefined;
  const taxAmount =
    raw.tax_amount !== undefined && raw.tax_amount !== null && Number.isFinite(Number(raw.tax_amount))
      ? Number(raw.tax_amount)
      : undefined;
  const lineTotal =
    raw.line_total !== undefined && raw.line_total !== null && Number.isFinite(Number(raw.line_total))
      ? Number(raw.line_total)
      : undefined;

  return {
    id: productId,
    itemId: raw.id ?? raw.item_id,
    productId,
    name,
    description: "",
    price: Number.isFinite(price) ? price : 0,
    stock,
    sku: raw.sku ?? undefined,
    category: String(raw.category ?? "General"),
    image: resolved || fallback,
    fallbackImage: fallback,
    quantity: Math.max(1, Math.floor(Number(raw.quantity ?? 1) || 1)),
    ...(itemSubtotal !== undefined ? { subtotal: itemSubtotal } : {}),
    ...(raw.tax_enabled !== undefined && raw.tax_enabled !== null
      ? { taxEnabled: raw.tax_enabled }
      : {}),
    ...(raw.tax_name ? { taxName: raw.tax_name } : {}),
    ...(taxRate !== undefined ? { taxRate } : {}),
    ...(raw.price_includes_tax !== undefined && raw.price_includes_tax !== null
      ? { priceIncludesTax: raw.price_includes_tax }
      : {}),
    ...(taxAmount !== undefined ? { taxAmount } : {}),
    ...(lineTotal !== undefined ? { lineTotal } : {}),
  };
}

function normalizeStatusHistory(entries?: RawStatusHistoryEntry[] | null): OrderStatusHistoryEntry[] {
  if (!Array.isArray(entries)) return [];
  return entries.map((entry) => ({
    id: entry.id ? String(entry.id) : undefined,
    status: normalizeOrderStatus(entry.new_status ?? entry.status),
    note: entry.note ?? null,
    changedBy: entry.changed_by ?? null,
    createdAt: entry.created_at ?? entry.createdAt ?? new Date().toISOString(),
  }));
}

export function normalizeOrder(raw: RawOrder): PurchaseOrder {
  const items = Array.isArray(raw.items) ? raw.items.map(normalizeOrderItem) : [];
  const computedSubtotal = items.reduce((sum, item) => sum + item.price * item.quantity, 0);
  const subtotal = Number(raw.subtotal_amount ?? raw.subtotal ?? computedSubtotal);
  const taxAmountRaw =
    raw.tax_amount !== undefined && raw.tax_amount !== null ? Number(raw.tax_amount) : undefined;
  const taxAmount =
    taxAmountRaw !== undefined && Number.isFinite(taxAmountRaw) ? taxAmountRaw : undefined;
  const rawDiscount = raw.discount_amount ?? raw.discount;
  const discount =
    rawDiscount !== undefined && rawDiscount !== null ? Number(rawDiscount) : undefined;
  const explicitShipping = raw.delivery_fee ?? raw.shipping_fee ?? raw.shipping;
  const rawTotal = raw.total_amount ?? raw.total;
  const parsedTotal = rawTotal !== undefined && rawTotal !== null ? Number(rawTotal) : undefined;
  const shipping =
    explicitShipping !== undefined && explicitShipping !== null
      ? Number(explicitShipping)
      : parsedTotal !== undefined && Number.isFinite(parsedTotal)
        ? Math.max(0, parsedTotal - Math.max(0, subtotal + (taxAmount ?? 0) - (discount ?? 0)))
        : 0;
  const total =
    parsedTotal !== undefined && Number.isFinite(parsedTotal)
      ? parsedTotal
      : Math.max(0, subtotal + (taxAmount ?? 0) - (discount ?? 0)) + shipping;
  const status = normalizeOrderStatus(raw.status);
  const statusHistory = normalizeStatusHistory(raw.status_history ?? raw.history);
  const cancelledNote =
    status === "cancelled"
      ? [...statusHistory].reverse().find((h) => h.status === "cancelled" && h.note)?.note ??
        undefined
      : undefined;
  const normalizedPaymentMethod: PaymentMethod | undefined = (() => {
    switch (raw.payment_method?.trim().toUpperCase()) {
      case "COD":
        return "Cash on Delivery";
      case "ESEWA":
        return "eSewa";
      case "KHALTI":
        return "Khalti";
      default:
        return undefined;
    }
  })();

  return {
    id: String(raw.id),
    orderNumber: raw.order_number ? String(raw.order_number) : String(raw.id),
    cartName: "Order",
    items,
    subtotal: Number.isFinite(subtotal) ? subtotal : computedSubtotal,
    ...(taxAmount !== undefined ? { taxAmount } : {}),
    ...(discount !== undefined && Number.isFinite(discount) && discount > 0
      ? { discount, promoCode: raw.promo_code ?? undefined }
      : {}),
    shipping: Number.isFinite(shipping) ? shipping : 0,
    total: Number.isFinite(total) ? total : computedSubtotal,
    createdAt: raw.created_at ?? raw.createdAt ?? new Date().toISOString(),
    updatedAt: raw.updated_at ?? raw.updatedAt,
    status,
    rejectionReason: cancelledNote,
    shippingAddress: raw.shipping_address ?? raw.shippingAddress ?? undefined,
    notes: raw.notes ?? undefined,
    ...(normalizedPaymentMethod ? { paymentMethod: normalizedPaymentMethod } : {}),
    userId: raw.user_id ?? raw.user?.id,
    userName: raw.user_name ?? raw.user?.name ?? undefined,
    userEmail:
      raw.user_email ?? raw.userEmail ?? raw.user?.email ?? raw.user_id ?? "Customer",
    statusHistory,
  };
}

function extractOrderList(payload: unknown): {
  orders: RawOrder[];
  pagination?: PaginationMeta;
} {
  if (Array.isArray(payload)) {
    return { orders: payload as RawOrder[] };
  }
  if (payload && typeof payload === "object") {
    const obj = payload as Record<string, unknown>;
    const pagination = obj.pagination as PaginationMeta | undefined;
    if (Array.isArray(obj.data)) return { orders: obj.data as RawOrder[], pagination };
    if (Array.isArray(obj.orders)) return { orders: obj.orders as RawOrder[], pagination };
    if (obj.data && typeof obj.data === "object") {
      const inner = obj.data as Record<string, unknown>;
      if (Array.isArray(inner.orders)) {
        return {
          orders: inner.orders as RawOrder[],
          pagination: (inner.pagination as PaginationMeta | undefined) ?? pagination,
        };
      }
      if (Array.isArray(inner.items)) {
        return {
          orders: inner.items as RawOrder[],
          pagination: (inner.pagination as PaginationMeta | undefined) ?? pagination,
        };
      }
    }
  }
  return { orders: [] };
}

function extractSingleOrder(payload: unknown): RawOrder {
  if (payload && typeof payload === "object") {
    const obj = payload as Record<string, unknown>;
    if (obj.data && typeof obj.data === "object") return obj.data as RawOrder;
    if (obj.order && typeof obj.order === "object") return obj.order as RawOrder;
  }
  return payload as RawOrder;
}

function buildOrderQuery(params?: AdminOrderListQuery): string {
  const sp = new URLSearchParams();
  if (!params) return "";
  if (params.page !== undefined) sp.set("page", String(params.page));
  if (params.limit !== undefined) sp.set("limit", String(params.limit));
  if (params.status) sp.set("status", params.status);
  if (params.user_id?.trim()) sp.set("user_id", params.user_id.trim());
  const qs = sp.toString();
  return qs ? `?${qs}` : "";
}

export async function createOrderApi(input: CreateOrderInput): Promise<PurchaseOrder> {
  const payload = await apiFetch<unknown>("/orders", {
    method: "POST",
    auth: true,
    body: JSON.stringify({
      shipping_address: input.shipping_address.trim(),
      ...(input.notes?.trim() ? { notes: input.notes.trim() } : {}),
    }),
  });
  return normalizeOrder(extractSingleOrder(payload));
}

export async function fetchOrdersApi(
  params: OrderListQuery = { page: 1, limit: 20 },
): Promise<PaginatedOrdersResult> {
  const qs = buildOrderQuery(params);
  const payload = await apiFetch<unknown>(`/orders${qs}`, {
    method: "GET",
    auth: true,
  });
  const extracted = extractOrderList(payload);
  const orders = extracted.orders.map(normalizeOrder);
  return {
    orders,
    pagination: extracted.pagination ?? {
      page: params.page ?? 1,
      limit: params.limit ?? 20,
      total: orders.length,
      total_pages: orders.length > 0 ? 1 : 0,
    },
  };
}

export async function fetchOrderDetailApi(orderId: string): Promise<PurchaseOrder> {
  const payload = await apiFetch<unknown>(`/orders/${encodeURIComponent(orderId)}`, {
    method: "GET",
    auth: true,
  });
  return normalizeOrder(extractSingleOrder(payload));
}

export async function cancelOrderApi(orderId: string): Promise<PurchaseOrder> {
  const payload = await apiFetch<unknown>(`/orders/${encodeURIComponent(orderId)}/cancel`, {
    method: "POST",
    auth: true,
  });
  return normalizeOrder(extractSingleOrder(payload));
}

export async function fetchAdminOrdersApi(
  params: AdminOrderListQuery = { page: 1, limit: 20 },
): Promise<PaginatedOrdersResult> {
  const qs = buildOrderQuery(params);
  const payload = await apiFetch<unknown>(`/admin/orders${qs}`, {
    method: "GET",
    auth: true,
  });
  const extracted = extractOrderList(payload);
  const orders = extracted.orders.map(normalizeOrder);
  return {
    orders,
    pagination: extracted.pagination ?? {
      page: params.page ?? 1,
      limit: params.limit ?? 20,
      total: orders.length,
      total_pages: orders.length > 0 ? 1 : 0,
    },
  };
}

export async function fetchAdminOrderDetailApi(orderId: string): Promise<PurchaseOrder> {
  const payload = await apiFetch<unknown>(`/admin/orders/${encodeURIComponent(orderId)}`, {
    method: "GET",
    auth: true,
  });
  return normalizeOrder(extractSingleOrder(payload));
}

export async function updateAdminOrderStatusApi(
  orderId: string,
  input: { status: OrderStatus; note?: string },
): Promise<PurchaseOrder> {
  const payload = await apiFetch<unknown>(
    `/admin/orders/${encodeURIComponent(orderId)}/status`,
    {
      method: "PATCH",
      auth: true,
      body: JSON.stringify({
        status: input.status,
        ...(input.note?.trim() ? { note: input.note.trim() } : {}),
      }),
    },
  );
  return normalizeOrder(extractSingleOrder(payload));
}

export async function updateAdminOrderItemApi(
  orderId: string,
  itemId: string | number,
  quantity: number,
): Promise<PurchaseOrder> {
  const payload = await apiFetch<unknown>(
    `/admin/orders/${encodeURIComponent(orderId)}/items/${encodeURIComponent(String(itemId))}`,
    {
      method: "PATCH",
      auth: true,
      body: JSON.stringify({ quantity: Math.max(1, Math.floor(quantity)) }),
    },
  );
  return normalizeOrder(extractSingleOrder(payload));
}

export async function deleteAdminOrderItemApi(
  orderId: string,
  itemId: string | number,
): Promise<PurchaseOrder> {
  const payload = await apiFetch<unknown>(
    `/admin/orders/${encodeURIComponent(orderId)}/items/${encodeURIComponent(String(itemId))}`,
    {
      method: "DELETE",
      auth: true,
    },
  );
  return normalizeOrder(extractSingleOrder(payload));
}
