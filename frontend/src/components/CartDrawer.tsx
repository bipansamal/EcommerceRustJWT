import { useEffect, useRef, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import {
  type CheckoutSummary,
  type InvoiceContact,
  type PaymentMethodCode,
  applyPromoApi,
  fetchCheckoutSummaryApi,
  fetchInvoiceContactApi,
  initiateEsewaPaymentApi,
  isEndpointUnavailableError,
  submitEsewaForm,
  updateInvoiceContactApi,
} from "../api/checkout";
import { fetchPublicTaxSettingsApi } from "../api/tax";
import { getAccessToken, getRefreshToken } from "../api/tokens";
import { formatPrice } from "../format";
import { useAuthStore } from "../store/authStore";
import { getMaxCartQuantity, selectTotal, useCartStore } from "../store/cartStore";
import { useOrderStore } from "../store/orderStore";
import type { Product, PurchaseOrder } from "../types";
import { calculateShippingFee } from "../utils/shippingDistance";
import { DeliveryLocationPicker, sanitizePhoneInput } from "./DeliveryLocationPicker";
import { CartIcon, CheckIcon, CloseIcon, PrinterIcon, ShieldIcon } from "./Icons";
import { OrderFulfillmentTracker } from "./OrderFulfillmentTracker";
import { OrderReceiptModal } from "./OrderReceiptModal";
import { EmptyState } from "./States";

const iconBtn =
  "flex h-7 w-7 items-center justify-center rounded-full border border-[#c9d8e8] bg-white text-sm font-semibold text-[#12233a] transition hover:border-[#12233a] hover:bg-[#ffffff] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#12233a] disabled:cursor-not-allowed disabled:opacity-40";

interface CartDrawerProps {
  products?: Product[];
  onClose: () => void;
  onViewHistory?: () => void;
  onOrderCompleted?: () => void;
}

export function CartDrawer({
  products = [],
  onClose,
  onViewHistory,
  onOrderCompleted,
}: CartDrawerProps) {
  const currentUser = useAuthStore((s) => s.currentUser);
  const openAuthModal = useAuthStore((s) => s.openAuthModal);
  const {
    items,
    cartName,
    deliveryLocation,
    serverSubtotal,
    serverTaxAmount,
    serverTotal,
    setCartName,
    setDeliveryLocation,
    syncStockFromCatalog,
    increase,
    decrease,
    removeItem,
    clear,
  } = useCartStore();
  const queryClient = useQueryClient();
  const placeOrder = useOrderStore((s) => s.placeOrder);
  const checkoutOrder = useOrderStore((s) => s.checkoutOrder);
  const total = useCartStore(selectTotal);
  const closeRef = useRef<HTMLButtonElement>(null);
  const [placedOrder, setPlacedOrder] = useState<PurchaseOrder | null>(null);
  const [receiptOrder, setReceiptOrder] = useState<PurchaseOrder | null>(null);
  const [stockError, setStockError] = useState<string | null>(null);
  const [placingOrder, setPlacingOrder] = useState(false);
  const [editingName, setEditingName] = useState(false);
  const [draftName, setDraftName] = useState(cartName);
  const [deliveryNote, setDeliveryNote] = useState("");
  const [forceEditDelivery, setForceEditDelivery] = useState(false);

  const [promoInput, setPromoInput] = useState("");
  const [appliedPromo, setAppliedPromo] = useState<{
    code: string;
    discountAmount: number;
  } | null>(null);
  const [promoLoading, setPromoLoading] = useState(false);
  const [promoError, setPromoError] = useState<string | null>(null);
  const [promoNotice, setPromoNotice] = useState<string | null>(null);

  const [invoiceContact, setInvoiceContact] = useState<InvoiceContact | null>(null);
  const [editingContact, setEditingContact] = useState(false);
  const [contactNameDraft, setContactNameDraft] = useState("");
  const [contactPhoneDraft, setContactPhoneDraft] = useState("");
  const [contactEmailDraft, setContactEmailDraft] = useState("");
  const [contactError, setContactError] = useState<string | null>(null);
  const [savingContact, setSavingContact] = useState(false);

  const [checkoutSummary, setCheckoutSummary] = useState<CheckoutSummary | null>(null);
  const [paymentMethod, setPaymentMethod] = useState<PaymentMethodCode>("COD");

  const isSignedIn = Boolean(currentUser && (getAccessToken() || getRefreshToken()));

  const taxSettingsQuery = useQuery({
    queryKey: ["tax-settings"],
    queryFn: () => fetchPublicTaxSettingsApi().catch(() => null),
    staleTime: 60_000,
    retry: false,
  });
  const publicTaxSettings = taxSettingsQuery.data ?? null;

  useEffect(() => {
    setDraftName(cartName);
  }, [cartName]);

  // Fetch /api/checkout/invoice-contact when signed in
  useEffect(() => {
    if (!isSignedIn) {
      setInvoiceContact(null);
      return;
    }
    let active = true;
    fetchInvoiceContactApi()
      .then((contact) => {
        if (!active) return;
        setInvoiceContact(contact);
        setContactNameDraft(contact.fullName || currentUser?.name || "");
        setContactPhoneDraft(contact.phone || deliveryLocation?.phone || "");
        setContactEmailDraft(contact.email || currentUser?.email || "");
      })
      .catch(() => {
        if (!active) return;
        setContactNameDraft(deliveryLocation?.fullName || currentUser?.name || "");
        setContactPhoneDraft(deliveryLocation?.phone || "");
        setContactEmailDraft(currentUser?.email || "");
      });
    return () => {
      active = false;
    };
  }, [isSignedIn, currentUser?.name, currentUser?.email, deliveryLocation?.fullName, deliveryLocation?.phone]);

  // Sync /api/checkout/summary whenever items, saved addressId, or appliedPromo changes
  const cartItemCountKey = items.map((i) => `${i.id}:${i.quantity}`).join("|");
  useEffect(() => {
    if (!isSignedIn || items.length === 0) {
      setCheckoutSummary(null);
      return;
    }
    let active = true;
    fetchCheckoutSummaryApi({
      address_id: deliveryLocation?.addressId,
      promo_code: appliedPromo?.code,
    })
      .then((summary) => {
        if (active) setCheckoutSummary(summary);
      })
      .catch(() => {
        if (active) setCheckoutSummary(null);
      });
    return () => {
      active = false;
    };
  }, [isSignedIn, items.length, cartItemCountKey, deliveryLocation?.addressId, appliedPromo?.code]);

  useEffect(() => {
    closeRef.current?.focus();
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !receiptOrder) onClose();
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [onClose, receiptOrder]);

  const fallbackDeliveryFee =
    items.length === 0 || !deliveryLocation
      ? 0
      : deliveryLocation.deliveryFee !== undefined
        ? deliveryLocation.deliveryFee
        : calculateShippingFee(deliveryLocation.distanceKm);

  const effectiveSubtotal = checkoutSummary?.subtotalAmount ?? serverSubtotal ?? total;
  const effectiveTaxAmount = checkoutSummary?.taxAmount ?? serverTaxAmount ?? 0;
  const shippingCost = deliveryLocation
    ? deliveryLocation.addressId && checkoutSummary
      ? checkoutSummary.deliveryFee
      : fallbackDeliveryFee
    : 0;
  const discountAmount = checkoutSummary?.discountAmount ?? appliedPromo?.discountAmount ?? 0;
  const hasInclusiveTax =
    effectiveTaxAmount === 0 &&
    (items.some((item) => item.taxEnabled === true && item.priceIncludesTax === true) ||
      Boolean(publicTaxSettings?.taxEnabled && publicTaxSettings.priceIncludesTax));
  const pendingExcludedTaxRate =
    effectiveTaxAmount === 0 &&
    serverTaxAmount === null &&
    publicTaxSettings?.taxEnabled &&
    !publicTaxSettings.priceIncludesTax &&
    publicTaxSettings.defaultTaxRate > 0
      ? publicTaxSettings.defaultTaxRate
      : null;

  const preShippingTotal = serverTotal ?? effectiveSubtotal + effectiveTaxAmount;
  const payableTotal =
    checkoutSummary && checkoutSummary.totalAmount > 0 && deliveryLocation?.addressId
      ? checkoutSummary.totalAmount
      : Math.max(0, preShippingTotal - discountAmount) + shippingCost;

  const handleApplyPromo = async (e: React.FormEvent) => {
    e.preventDefault();
    const cleanCode = promoInput.trim().toUpperCase();
    if (!cleanCode) {
      setPromoError("Enter a promo code.");
      return;
    }
    if (!isSignedIn) {
      openAuthModal({
        mode: "signin",
        reason: "Sign in to validate and apply a promo code.",
      });
      return;
    }
    setPromoLoading(true);
    setPromoError(null);
    setPromoNotice(null);
    try {
      const res = await applyPromoApi({
        code: cleanCode,
        address_id: deliveryLocation?.addressId,
      });
      setAppliedPromo({ code: res.code, discountAmount: res.discountAmount });
      setPromoInput(res.code);
      setPromoNotice(res.message ?? `Applied ${res.code}`);
    } catch (err) {
      setAppliedPromo(null);
      setPromoError(
        isEndpointUnavailableError(err)
          ? "Promo endpoint is not active on this backend."
          : err instanceof Error
            ? err.message
            : "Promo code is invalid or expired.",
      );
    } finally {
      setPromoLoading(false);
    }
  };

  const handleSaveContact = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!isSignedIn) {
      setEditingContact(false);
      return;
    }
    setSavingContact(true);
    setContactError(null);
    try {
      const updated = await updateInvoiceContactApi({
        full_name: contactNameDraft.trim() || undefined,
        phone_number: contactPhoneDraft.trim() || undefined,
        email: contactEmailDraft.trim() || undefined,
      });
      setInvoiceContact(updated);
      setEditingContact(false);
    } catch (err) {
      setContactError(
        err instanceof Error ? err.message : "Could not update invoice contact.",
      );
    } finally {
      setSavingContact(false);
    }
  };

  const handleSaveName = (e: React.FormEvent) => {
    e.preventDefault();
    setCartName(draftName);
    setEditingName(false);
  };

  const handleBuyClick = async () => {
    if (!currentUser) {
      openAuthModal({
        mode: "signin",
        reason: "Sign in or create an account to complete your purchase.",
        pendingAction: { type: "checkout" },
      });
      return;
    }

    if (!deliveryLocation) {
      setStockError("Please choose your delivery region, city, and area before buying.");
      setForceEditDelivery(true);
      return;
    }

    const cleanPhone = (deliveryLocation.phone ?? "").trim();
    if (cleanPhone && !/^[+]?[\d\s-]{7,15}$/.test(cleanPhone)) {
      setStockError("Please enter a valid contact phone number (7 to 15 digits).");
      setForceEditDelivery(true);
      return;
    }

    const catalogById = new Map(products.map((p) => [String(p.id), p]));
    const itemsWithLatestStock = items.map((item) => {
      const latest = catalogById.get(String(item.id));
      return {
        ...item,
        stock: latest?.stock ?? item.stock,
      };
    });

    const invalidItem = itemsWithLatestStock.find((item) => {
      const maxQty = getMaxCartQuantity(item);
      return maxQty <= 0 || item.quantity > maxQty;
    });

    if (invalidItem) {
      if (products.length > 0) {
        syncStockFromCatalog(products);
      }
      const maxQty = getMaxCartQuantity(invalidItem);
      setStockError(
        maxQty <= 0
          ? `"${invalidItem.name}" is now out of stock and was removed from your cart.`
          : `Only ${maxQty} unit(s) of "${invalidItem.name}" are available. Cart updated.`,
      );
      return;
    }

    setStockError(null);
    setPlacingOrder(true);

    try {
      const recipientPrefix = deliveryLocation.fullName
        ? `${deliveryLocation.fullName} (${deliveryLocation.deliveryLabel ?? "HOME"}) - `
        : "";
      const shippingAddress = `${recipientPrefix}${deliveryLocation.label} (${deliveryLocation.distanceKm} km from hub)${
        cleanPhone ? `, Tel: ${cleanPhone}` : ""
      }`;
      const paymentLabel =
        paymentMethod === "ESEWA" ? "eSewa" : "Cash on Delivery (COD)";

      const noteParts = [
        `Payment: ${paymentLabel}`,
        `Delivery fee: ${formatPrice(shippingCost)}`,
        appliedPromo ? `Promo ${appliedPromo.code}: -${formatPrice(discountAmount)}` : null,
        deliveryNote.trim() || null,
      ].filter(Boolean);

      let backendOrder: PurchaseOrder;
      if (deliveryLocation.addressId) {
        try {
          backendOrder = await checkoutOrder({
            address_id: deliveryLocation.addressId,
            promo_code: appliedPromo?.code,
            payment_method: paymentMethod,
            notes: deliveryNote.trim() || undefined,
          });
        } catch (checkoutErr) {
          if (isEndpointUnavailableError(checkoutErr)) {
            backendOrder = await placeOrder({
              shipping_address: shippingAddress,
              notes: noteParts.join(" | "),
            });
          } else {
            throw checkoutErr;
          }
        }
      } else {
        backendOrder = await placeOrder({
          shipping_address: shippingAddress,
          notes: noteParts.join(" | "),
        });
      }

      if (paymentMethod === "ESEWA") {
        const origin = window.location.origin;
        const esewaInit = await initiateEsewaPaymentApi({
          order_id: backendOrder.id,
          success_url: `${origin}/?esewa_status=success`,
          failure_url: `${origin}/?esewa_status=failure`,
        });
        setStockError(null);
        submitEsewaForm(esewaInit.payment_url, esewaInit.form_fields);
        window.setTimeout(() => {
          setPlacingOrder(false);
          setStockError(
            "Redirecting to eSewa is taking longer than expected. eSewa's sandbox server (rc-epay.esewa.com.np) may be unreachable right now. Your order has been saved as pending.",
          );
        }, 6000);
        return;
      }

      const hydratedOrder: PurchaseOrder = {
        ...backendOrder,
        cartName,
        items: backendOrder.items.length > 0 ? backendOrder.items : itemsWithLatestStock,
        subtotal: backendOrder.subtotal > 0 ? backendOrder.subtotal : effectiveSubtotal,
        shipping: backendOrder.shipping > 0 ? backendOrder.shipping : shippingCost,
        ...(discountAmount > 0 && !backendOrder.discount
          ? { discount: discountAmount, promoCode: appliedPromo?.code }
          : {}),
        total: backendOrder.total > 0 ? backendOrder.total : payableTotal,
        deliveryLocation,
        contactPhone: cleanPhone || invoiceContact?.phone || undefined,
        deliveryNote: deliveryNote.trim() || undefined,
        paymentMethod: paymentLabel,
        userEmail: backendOrder.userEmail || currentUser.email,
      };

      setPlacedOrder(hydratedOrder);
      setReceiptOrder(hydratedOrder);
      setAppliedPromo(null);
      setPromoInput("");
      setPromoNotice(null);
      setPromoError(null);
      clear({ skipRemote: true });
      void queryClient.invalidateQueries({ queryKey: ["products"] });
      void queryClient.invalidateQueries({ queryKey: ["admin-products"] });
      void queryClient.invalidateQueries({ queryKey: ["admin-dashboard"] });
      onOrderCompleted?.();
    } catch (err) {
      setStockError(
        err instanceof Error
          ? err.message
          : "Unable to place order. Please review your cart and try again.",
      );
    } finally {
      setPlacingOrder(false);
    }
  };

  return (
    <div
      className="fixed inset-0 z-40 overflow-y-auto bg-[#F5F7FA]"
      role="presentation"
    >
      <aside
        id="cart-drawer"
        aria-label="Shopping cart"
        className="flex min-h-full w-full flex-col bg-[#F5F7FA]"
      >
        {/* Clean Full-Width Deep Blue Checkout Bar */}
        <div className="sticky top-0 z-20 bg-[#123C70] text-white shadow-sm">
          <div className="mx-auto flex max-w-6xl items-center justify-between gap-4 px-4 py-3.5 sm:px-6">
            <div className="min-w-0 flex-1">
              {editingName ? (
                <form onSubmit={handleSaveName} className="flex max-w-sm items-center gap-2">
                  <label htmlFor="cart-name-input" className="sr-only">
                    Cart name
                  </label>
                  <input
                    id="cart-name-input"
                    type="text"
                    maxLength={28}
                    value={draftName}
                    onChange={(e) => setDraftName(e.target.value)}
                    placeholder="Name your cart"
                    autoFocus
                    className="w-full rounded-lg border border-white/25 bg-white px-3 py-1.5 text-sm font-semibold text-[#12233a] focus:outline-none"
                  />
                  <button
                    type="submit"
                    className="rounded-lg bg-[#F5B82E] px-3 py-1.5 text-xs font-bold text-[#202B3C] hover:bg-[#e5a920]"
                  >
                    Save
                  </button>
                </form>
              ) : (
                <div className="flex flex-wrap items-center gap-2.5">
                  <h2 className="inline-flex items-center gap-2 truncate text-lg font-extrabold tracking-tight text-white">
                    <CartIcon className="h-5 w-5 shrink-0 text-[#F5B82E]" />
                    <span>{cartName}</span>
                  </h2>
                  <button
                    type="button"
                    onClick={() => {
                      setDraftName(cartName);
                      setEditingName(true);
                    }}
                    className="shrink-0 rounded-md border border-white/25 bg-white/10 px-2.5 py-0.5 text-[11px] font-semibold text-white transition hover:bg-white/20"
                  >
                    Rename
                  </button>
                  <span className="hidden text-xs text-white/75 sm:inline">
                    &middot;{" "}
                    {currentUser ? (
                      <>
                        Signed in as <strong className="font-semibold text-white">{currentUser.name}</strong>
                      </>
                    ) : (
                      "Guest checkout (sign in required to place order)"
                    )}
                  </span>
                </div>
              )}
            </div>

            <button
              ref={closeRef}
              type="button"
              onClick={onClose}
              aria-label="Close cart"
              className="inline-flex shrink-0 items-center gap-1.5 rounded-lg border border-white/25 bg-white/10 px-3.5 py-2 text-xs font-semibold text-white transition hover:bg-white/20 focus-visible:outline-2 focus-visible:outline-[#F5B82E]"
            >
              <CloseIcon className="h-3.5 w-3.5" />
              <span>Close</span>
            </button>
          </div>

          {/* Slim Delivery Status Strip */}
          <div className="border-t border-white/10 bg-[#0E315C] px-4 py-2 sm:px-6">
            <div className="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-2 text-xs text-white/90">
              <span>
                {items.length === 0
                  ? "Add items and enter your delivery details to calculate shipping."
                  : deliveryLocation
                    ? `Delivery to ${deliveryLocation.label} (${deliveryLocation.distanceKm} km from hub): ${formatPrice(shippingCost)}`
                    : "Choose your region, city, and area below to calculate your delivery fee."}
              </span>
              {!placedOrder && items.length > 0 && (
                <span className="font-semibold text-[#F5B82E]">
                  {items.reduce((sum, i) => sum + i.quantity, 0)}{" "}
                  {items.reduce((sum, i) => sum + i.quantity, 0) === 1 ? "item" : "items"} &middot;{" "}
                  Cash on Delivery (COD)
                </span>
              )}
            </div>
          </div>
        </div>

        {/* Centered Single-Page Workspace */}
        <div className="mx-auto w-full max-w-6xl flex-1 px-4 py-6 pb-12 sm:px-6 sm:py-8">
          {placedOrder ? (
            <div className="mx-auto max-w-2xl rounded-2xl border border-[#D8E5DA] bg-white p-6 text-center shadow-xs sm:p-8">
              <div className="mx-auto flex h-12 w-12 items-center justify-center rounded-full bg-[#16865B] text-white">
                <CheckIcon className="h-6 w-6" />
              </div>
              <h3 className="mt-4 text-xl font-bold text-[#12233a]">Order Confirmed</h3>
              <p className="mt-1 text-sm text-[#4f5f75]">
                Reference <span className="font-semibold text-[#12233a]">{placedOrder.id}</span> for{" "}
                <span className="font-semibold text-[#12233a]">{placedOrder.cartName}</span> has been registered for{" "}
                <span className="font-medium">{placedOrder.userEmail}</span>.
              </p>

              <OrderFulfillmentTracker order={placedOrder} variant="detailed" />

              <div className="mt-5 rounded-xl border border-[#E5E9F0] bg-[#F8FAFC] p-4 text-left text-xs">
                <div className="flex items-center justify-between border-b border-[#E5E9F0] pb-2">
                  <span className="font-bold text-[#12233a]">Receipt Summary</span>
                  <span className="rounded bg-[#EEF5FC] px-2 py-0.5 text-[10px] font-bold text-[#123C70]">
                    {placedOrder.paymentMethod ?? "Cash on Delivery"}
                  </span>
                </div>
                <ul className="mt-2 divide-y divide-[#EEF3F9]">
                  {placedOrder.items.map((item, idx) => (
                    <li
                      key={`${item.id}-${idx}`}
                      className="flex items-center justify-between gap-2 py-1.5"
                    >
                      <span className="truncate text-[#33465f]">
                        {item.name} × {item.quantity}
                      </span>
                      <span className="shrink-0 font-semibold text-[#12233a]">
                        {formatPrice(item.price * item.quantity)}
                      </span>
                    </li>
                  ))}
                </ul>
                <div className="mt-2 space-y-1 border-t border-[#E5E9F0] pt-2 text-[11px] text-[#5b6b80]">
                  <p className="flex justify-between">
                    <span>Subtotal</span>
                    <span>{formatPrice(placedOrder.subtotal)}</span>
                  </p>
                  {placedOrder.taxAmount && placedOrder.taxAmount > 0 ? (
                    <p className="flex justify-between">
                      <span>Tax</span>
                      <span>{formatPrice(placedOrder.taxAmount)}</span>
                    </p>
                  ) : null}
                  {placedOrder.discount && placedOrder.discount > 0 ? (
                    <p className="flex justify-between font-semibold text-[#16865B]">
                      <span>Discount</span>
                      <span>-{formatPrice(placedOrder.discount)}</span>
                    </p>
                  ) : null}
                  <p className="flex justify-between">
                    <span>Delivery Fee</span>
                    <span>{formatPrice(placedOrder.shipping)}</span>
                  </p>
                  <p className="flex justify-between pt-1 text-xs font-extrabold text-[#12233a]">
                    <span>Total Paid / Payable</span>
                    <span>{formatPrice(placedOrder.total)}</span>
                  </p>
                </div>
              </div>

              <div className="mt-6 flex flex-wrap justify-center gap-2.5">
                <button
                  type="button"
                  onClick={() => setReceiptOrder(placedOrder)}
                  className="inline-flex items-center gap-1.5 rounded-lg border border-[#c9d8e8] bg-white px-4 py-2.5 text-xs font-semibold text-[#12233a] transition hover:border-[#123C70]"
                >
                  <PrinterIcon className="h-3.5 w-3.5" />
                  <span>View Receipt</span>
                </button>
                {onViewHistory && (
                  <button
                    type="button"
                    onClick={() => {
                      setPlacedOrder(null);
                      onClose();
                      onViewHistory();
                    }}
                    className="rounded-lg border border-[#123C70] bg-white px-5 py-2.5 text-xs font-semibold text-[#123C70] transition hover:bg-[#EEF5FC]"
                  >
                    View Order History
                  </button>
                )}
                <button
                  type="button"
                  onClick={() => {
                    setPlacedOrder(null);
                    onClose();
                  }}
                  className="rounded-lg bg-[#123C70] px-5 py-2.5 text-xs font-semibold text-white transition hover:bg-[#0E315C]"
                >
                  Continue Shopping
                </button>
              </div>
            </div>
          ) : items.length === 0 ? (
            <div className="mx-auto max-w-lg rounded-2xl border border-[#E5E9F0] bg-white p-8 shadow-xs">
              <EmptyState
                title="Your cart is empty"
                description="Add a product from the catalog to get started."
                action={
                  <button
                    type="button"
                    onClick={onClose}
                    className="rounded-lg bg-[#123C70] px-5 py-2.5 text-xs font-semibold text-white transition hover:bg-[#0E315C]"
                  >
                    Continue Shopping
                  </button>
                }
              />
            </div>
          ) : (
            <div className="grid grid-cols-1 gap-6 lg:grid-cols-[minmax(0,1.45fr)_380px] lg:items-start">
              {/* Left Column: Items + Delivery Information + Delivery Note */}
              <div className="space-y-5">
                <div className="rounded-xl border border-[#E5E9F0] bg-white p-4 sm:p-5">
                  <div className="mb-3 flex items-center justify-between border-b border-[#F1F5F9] pb-2.5">
                    <h3 className="text-sm font-bold text-[#202B3C]">
                      Cart Items ({items.reduce((sum, i) => sum + i.quantity, 0)})
                    </h3>
                    <button
                      type="button"
                      onClick={() => clear()}
                      className="text-xs font-semibold text-[#687386] transition hover:text-[#B42318]"
                    >
                      Clear cart
                    </button>
                  </div>
                  <ul className="divide-y divide-[#F1F5F9]">
                    {items.map((item) => (
                      <li
                        key={item.id}
                        className="flex flex-wrap items-center gap-3.5 py-3.5 first:pt-1 last:pb-1 sm:flex-nowrap"
                      >
                        <img
                          src={item.image}
                          alt={item.name}
                          onError={(e) => {
                            if (item.fallbackImage && e.currentTarget.src !== item.fallbackImage) {
                              e.currentTarget.src = item.fallbackImage;
                            }
                          }}
                          className="h-16 w-20 shrink-0 rounded-lg border border-[#E5E9F0] bg-[#F5F7FA] object-cover"
                        />
                        <div className="min-w-0 flex-1">
                          <p className="truncate text-sm font-bold text-[#12233a]">{item.name}</p>
                          <p className="text-xs text-[#66768c]">{item.colorway ?? item.category}</p>
                          <p className="mt-1 text-sm font-semibold text-[#123C70]">
                            {formatPrice(item.lineTotal ?? item.price * item.quantity)}
                            {item.taxEnabled && item.taxRate !== undefined && (
                              <span className="ml-2 text-[10px] font-medium text-[#687386]">
                                ({item.taxName ?? "Tax"} {item.taxRate}%
                                {item.priceIncludesTax ? " incl." : ""})
                              </span>
                            )}
                          </p>
                        </div>
                        <div className="flex items-center gap-3 sm:flex-col sm:items-end sm:gap-2">
                          <div className="flex items-center gap-1.5">
                            <button
                              type="button"
                              className={iconBtn}
                              onClick={() => decrease(item.id)}
                              aria-label={`Decrease quantity of ${item.name}`}
                            >
                              −
                            </button>
                            <span
                              aria-label={`Quantity of ${item.name}`}
                              className="w-6 text-center text-xs font-bold text-[#12233a]"
                            >
                              {item.quantity}
                            </span>
                            <button
                              type="button"
                              className={iconBtn}
                              disabled={
                                item.quantity >=
                                getMaxCartQuantity({
                                  stock:
                                    products.find((p) => p.id === item.id)?.stock ?? item.stock,
                                })
                              }
                              onClick={() => increase(item.id)}
                              aria-label={`Increase quantity of ${item.name}`}
                            >
                              +
                            </button>
                          </div>
                          <button
                            type="button"
                            onClick={() => removeItem(item.id)}
                            aria-label={`Remove ${item.name} from cart`}
                            className="text-[11px] font-semibold text-[#A13B28] hover:underline focus-visible:outline-2 focus-visible:outline-[#A13B28]"
                          >
                            Remove
                          </button>
                        </div>
                      </li>
                    ))}
                  </ul>
                </div>

                <DeliveryLocationPicker
                  value={deliveryLocation}
                  forceEditing={forceEditDelivery}
                  onEditingChange={(isEd) => {
                    if (!isEd) setForceEditDelivery(false);
                  }}
                  onChange={(loc) => {
                    setDeliveryLocation(loc);
                    if (stockError) {
                      setStockError(null);
                    }
                  }}
                />

                <div className="rounded-xl border border-[#E5E9F0] bg-white p-4">
                  <label htmlFor="checkout-note" className="mb-1.5 block text-xs font-semibold text-[#202B3C]">
                    Delivery Note (Optional)
                  </label>
                  <input
                    id="checkout-note"
                    type="text"
                    value={deliveryNote}
                    onChange={(e) => setDeliveryNote(e.target.value)}
                    placeholder="Gate instructions or preferred delivery time"
                    className="w-full rounded border border-[#D5DCE6] bg-white px-3 py-2 text-xs text-[#202B3C] placeholder:text-[#94A3B8] focus:border-[#123C70] focus:outline-none"
                  />
                </div>
              </div>

              {/* Right Column: Sticky Order Summary */}
              <div className="space-y-4 rounded-xl border border-[#E5E9F0] bg-white p-5 shadow-xs lg:sticky lg:top-28">
                {/* Promotion */}
                <div>
                  <h3 className="mb-2 text-xs font-bold text-[#202B3C]">Promotion</h3>
                  <form onSubmit={(e) => void handleApplyPromo(e)} className="flex items-center gap-2">
                    <label htmlFor="cart-promo-input" className="sr-only">
                      Promo code
                    </label>
                    <input
                      id="cart-promo-input"
                      type="text"
                      value={promoInput}
                      onChange={(e) => setPromoInput(e.target.value)}
                      placeholder="Enter Promo Code"
                      className="min-w-0 flex-1 rounded border border-[#D5DCE6] bg-white px-3 py-2 text-xs font-semibold uppercase text-[#202B3C] placeholder:normal-case placeholder:font-normal placeholder:text-[#94A3B8] focus:border-[#123C70] focus:outline-none"
                    />
                    {appliedPromo ? (
                      <button
                        type="button"
                        onClick={() => {
                          setAppliedPromo(null);
                          setPromoInput("");
                          setPromoNotice(null);
                          setPromoError(null);
                        }}
                        className="rounded border border-[#D5DCE6] bg-white px-3 py-2 text-xs font-semibold text-[#687386] hover:text-[#B42318]"
                      >
                        Remove
                      </button>
                    ) : (
                      <button
                        type="submit"
                        disabled={promoLoading}
                        className="rounded bg-[#123C70] px-4 py-2 text-xs font-bold uppercase text-white transition hover:bg-[#0E315C] disabled:opacity-60"
                      >
                        {promoLoading ? "..." : "APPLY"}
                      </button>
                    )}
                  </form>
                  {promoError && (
                    <p className="mt-1.5 text-[11px] font-medium text-[#B42318]">{promoError}</p>
                  )}
                  {appliedPromo && (
                    <p className="mt-1.5 text-[11px] font-semibold text-[#16865B]">
                      {promoNotice ? `${promoNotice}: ` : `Applied ${appliedPromo.code}: `}
                      -{formatPrice(discountAmount)}
                    </p>
                  )}
                </div>

                {/* Invoice and Contact Info */}
                <div className="border-t border-[#E5E9F0] pt-3">
                  <div className="flex items-center justify-between gap-2">
                    <h3 className="text-xs font-bold text-[#202B3C]">Invoice and Contact Info</h3>
                    <button
                      type="button"
                      onClick={() => {
                        if (isSignedIn) {
                          setEditingContact((prev) => !prev);
                        } else {
                          setForceEditDelivery(true);
                        }
                      }}
                      className="text-xs font-semibold text-[#123C70] hover:underline"
                    >
                      {editingContact ? "Close" : "Edit"}
                    </button>
                  </div>
                  {editingContact ? (
                    <form onSubmit={(e) => void handleSaveContact(e)} className="mt-2 space-y-2">
                      <input
                        aria-label="Invoice contact name"
                        value={contactNameDraft}
                        onChange={(e) => setContactNameDraft(e.target.value)}
                        placeholder="Full name"
                        className="w-full rounded border border-[#D5DCE6] bg-white px-2.5 py-1.5 text-xs text-[#202B3C]"
                      />
                      <input
                        aria-label="Invoice contact phone"
                        type="tel"
                        inputMode="tel"
                        maxLength={16}
                        value={contactPhoneDraft}
                        onChange={(e) => setContactPhoneDraft(sanitizePhoneInput(e.target.value))}
                        placeholder="e.g. 9841000000"
                        className="w-full rounded border border-[#D5DCE6] bg-white px-2.5 py-1.5 text-xs text-[#202B3C]"
                      />
                      <input
                        aria-label="Invoice contact email"
                        type="email"
                        value={contactEmailDraft}
                        onChange={(e) => setContactEmailDraft(e.target.value)}
                        placeholder="Email address"
                        className="w-full rounded border border-[#D5DCE6] bg-white px-2.5 py-1.5 text-xs text-[#202B3C]"
                      />
                      {contactError && (
                        <p className="text-[11px] font-medium text-[#B42318]">{contactError}</p>
                      )}
                      <button
                        type="submit"
                        disabled={savingContact}
                        className="rounded bg-[#123C70] px-3 py-1 text-[11px] font-bold text-white hover:bg-[#0E315C] disabled:opacity-60"
                      >
                        {savingContact ? "Saving..." : "Save Contact"}
                      </button>
                    </form>
                  ) : (
                    <p className="mt-1 text-[11px] text-[#687386]">
                      {invoiceContact?.fullName || deliveryLocation?.fullName || currentUser?.name
                        ? `${invoiceContact?.fullName || deliveryLocation?.fullName || currentUser?.name}${
                            invoiceContact?.phone || deliveryLocation?.phone
                              ? ` · ${invoiceContact?.phone || deliveryLocation?.phone}`
                              : ""
                          }${
                            invoiceContact?.email || currentUser?.email
                              ? ` · ${invoiceContact?.email || currentUser?.email}`
                              : ""
                          }`
                        : "Fill in your contact info in Delivery Information"}
                    </p>
                  )}
                </div>

                {/* Order Detail */}
                <div className="border-t border-[#E5E9F0] pt-3">
                  <h3 className="mb-2.5 text-xs font-bold text-[#202B3C]">Order Detail</h3>
                  <div className="space-y-1.5 text-xs">
                    <p className="flex justify-between text-[#475569]" aria-live="polite">
                      <span>
                        Items Total ({items.reduce((sum, i) => sum + i.quantity, 0)}{" "}
                        {items.reduce((sum, i) => sum + i.quantity, 0) === 1 ? "Item" : "Items"})
                      </span>
                      <span data-testid="cart-total" className="font-semibold text-[#202B3C]">
                        {formatPrice(effectiveSubtotal)}
                      </span>
                    </p>
                    {(effectiveTaxAmount > 0 || hasInclusiveTax || pendingExcludedTaxRate !== null) && (
                      <p className="flex justify-between text-[#475569]">
                        <span>Tax</span>
                        <span className="font-semibold text-[#202B3C]">
                          {effectiveTaxAmount > 0
                            ? formatPrice(effectiveTaxAmount)
                            : hasInclusiveTax
                              ? "Included"
                              : `Calculated (${pendingExcludedTaxRate}%)`}
                        </span>
                      </p>
                    )}
                    <p className="flex justify-between text-[#475569]">
                      <span>Delivery Fee</span>
                      <span className="font-semibold text-[#202B3C]">
                        {deliveryLocation ? formatPrice(shippingCost) : "Select area"}
                      </span>
                    </p>
                    {discountAmount > 0 && (
                      <p className="flex justify-between font-semibold text-[#16865B]">
                        <span>Discount{appliedPromo ? ` (${appliedPromo.code})` : ""}</span>
                        <span>-{formatPrice(discountAmount)}</span>
                      </p>
                    )}
                    <div className="border-t border-[#E5E9F0] pt-2">
                      <div className="flex items-baseline justify-between">
                        <span className="text-xs font-bold text-[#202B3C]">Total:</span>
                        <div className="text-right">
                          <span className="text-base font-extrabold text-[#123C70]">
                            {formatPrice(payableTotal)}
                          </span>
                          <p className="text-[10px] text-[#687386]">All taxes included</p>
                        </div>
                      </div>
                    </div>
                  </div>
                </div>

                {/* Payment Method */}
                <div className="border-t border-[#E5E9F0] pt-3">
                  <p className="mb-2 text-[11px] font-semibold text-[#202B3C]">Payment Method</p>
                  <div className="space-y-2" role="radiogroup" aria-label="Payment method">
                    <button
                      type="button"
                      role="radio"
                      aria-checked={paymentMethod === "COD"}
                      onClick={() => setPaymentMethod("COD")}
                      className={`flex w-full items-center justify-between rounded-md border px-3 py-2 text-xs font-semibold transition ${
                        paymentMethod === "COD"
                          ? "border-[#123C70] bg-[#EEF5FC] text-[#123C70]"
                          : "border-[#E5E9F0] bg-white text-[#475569] hover:border-[#94A3B8]"
                      }`}
                    >
                      <span>Cash on Delivery (COD)</span>
                      <span
                        className={`rounded px-1.5 py-0.5 text-[10px] font-bold ${
                          paymentMethod === "COD"
                            ? "bg-[#123C70] text-white"
                            : "bg-[#F1F5F9] text-[#475569]"
                        }`}
                      >
                        COD
                      </span>
                    </button>

                    <button
                      type="button"
                      role="radio"
                      aria-checked={paymentMethod === "ESEWA"}
                      onClick={() => setPaymentMethod("ESEWA")}
                      className={`flex w-full items-center justify-between rounded-md border px-3 py-2 text-xs font-semibold transition ${
                        paymentMethod === "ESEWA"
                          ? "border-[#60BB46] bg-[#F2FBEF] text-[#2F7D1A]"
                          : "border-[#E5E9F0] bg-white text-[#475569] hover:border-[#60BB46]"
                      }`}
                    >
                      <span>eSewa Digital Wallet</span>
                      <span
                        className={`rounded px-1.5 py-0.5 text-[10px] font-bold ${
                          paymentMethod === "ESEWA"
                            ? "bg-[#60BB46] text-white"
                            : "bg-[#F1F5F9] text-[#475569]"
                        }`}
                      >
                        eSewa
                      </span>
                    </button>

                  </div>
                </div>

                {/* Validation & Submit */}
                <div className="space-y-2 pt-1">
                  {stockError && (
                    <p
                      role="alert"
                      className="rounded-lg border border-[#F5C2C0] bg-[#FFF1F0] px-3 py-2 text-xs font-medium text-[#B42318]"
                    >
                      {stockError}
                    </p>
                  )}
                  {!currentUser && (
                    <p className="flex items-center gap-2 rounded-lg border border-[#F7E5B7] bg-[#FEFBF2] px-3 py-2 text-xs font-medium text-[#9A6700]">
                      <CartIcon className="h-4 w-4 shrink-0" />
                      <span>Sign in or create an account to complete this order.</span>
                    </p>
                  )}

                  <button
                    type="button"
                    disabled={placingOrder}
                    onClick={() => void handleBuyClick()}
                    className="inline-flex w-full items-center justify-center gap-2 rounded-lg bg-[#F5B82E] px-5 py-2.5 text-sm font-bold text-[#202B3C] transition hover:bg-[#e5a920] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#123C70] disabled:opacity-60"
                  >
                    <span>
                      {placingOrder
                        ? paymentMethod === "ESEWA"
                          ? "Redirecting to eSewa..."
                          : "Placing Order..."
                        : currentUser
                          ? `Proceed to Pay · ${
                              paymentMethod === "ESEWA"
                                ? "eSewa"
                                : "COD"
                            } (${formatPrice(payableTotal)})`
                          : `Sign in to buy (${formatPrice(payableTotal)})`}
                    </span>
                  </button>
                </div>

                <p className="flex items-center justify-center gap-1.5 pt-1 text-[11px] text-[#687386]">
                  <ShieldIcon className="h-3.5 w-3.5 text-[#16865B]" />
                  <span>UrbanMarket warranty &amp; verified delivery</span>
                </p>
              </div>
            </div>
          )}
        </div>
      </aside>

      <OrderReceiptModal
        order={receiptOrder}
        onClose={() => setReceiptOrder(null)}
      />
    </div>
  );
}
