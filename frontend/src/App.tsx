import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { fetchCategories, fetchProducts } from "./api/products";
import { verifyEsewaPaymentApi } from "./api/checkout";
import { AdminPanel, type AdminTab } from "./components/AdminPanel";
import { AuthModal } from "./components/AuthModal";
import { CartDrawer } from "./components/CartDrawer";
import { CompareModal } from "./components/CompareModal";
import { CompareTray } from "./components/CompareTray";
import { Footer } from "./components/Footer";
import { Header } from "./components/Header";
import { Hero } from "./components/Hero";
import { CheckIcon, CloseIcon, CartIcon, LockIcon, MapPinIcon, ShieldIcon } from "./components/Icons";
import { OrderHistoryModal } from "./components/OrderHistoryModal";
import { ProductCard } from "./components/ProductCard";
import { QuickViewModal } from "./components/QuickViewModal";
import { SearchFilters } from "./components/SearchFilters";
import { EmptyState, ErrorState, LoadingState } from "./components/States";
import { Showcase } from "./components/Showcase";
import { formatPrice } from "./format";
import { useAuthStore } from "./store/authStore";
import { getMaxCartQuantity, selectCount, useCartStore } from "./store/cartStore";
import { useRecentStore } from "./store/recentStore";
import type { Product, SortOption } from "./types";

export default function App() {
  const [query, setQuery] = useState("");
  const [category, setCategory] = useState("");
  const [brand, setBrand] = useState("");
  const [sortBy, setSortBy] = useState<SortOption>("featured");
  const [gridDensity, setGridDensity] = useState<"comfort" | "compact">("comfort");
  const [minPrice, setMinPrice] = useState("");
  const [maxPrice, setMaxPrice] = useState("");
  const [inStockOnly, setInStockOnly] = useState(false);
  const [mobileFiltersOpen, setMobileFiltersOpen] = useState(false);
  const [visibleLimit, setVisibleLimit] = useState(24);
  const [cartOpen, setCartOpen] = useState(false);
  const [ordersOpen, setOrdersOpen] = useState(false);
  const [adminOpen, setAdminOpen] = useState(() => window.location.hash === "#admin");
  const [adminInitialTab, setAdminInitialTab] = useState<AdminTab>("products");
  const [quickViewProduct, setQuickViewProduct] = useState<Product | null>(null);
  const [toast, setToast] = useState<string | null>(null);
  const cartButtonRef = useRef<HTMLButtonElement>(null);

  const recentIds = useRecentStore((s) => s.recentIds);
  const clearRecent = useRecentStore((s) => s.clearRecent);

  const currentUser = useAuthStore((s) => s.currentUser);
  const isHydrating = useAuthStore((s) => s.isHydrating);
  const consumePendingAction = useAuthStore((s) => s.consumePendingAction);
  const hydrateSession = useAuthStore((s) => s.hydrateSession);
  const addItem = useCartStore((s) => s.addItem);
  const cartCount = useCartStore(selectCount);
  const cartError = useCartStore((s) => s.cartError);
  const clearCartError = useCartStore((s) => s.clearCartError);
  const syncStockFromCatalog = useCartStore((s) => s.syncStockFromCatalog);
  const queryClient = useQueryClient();

  const setAdminView = useCallback((open: boolean) => {
    setAdminOpen(open);
    const base = window.location.pathname + window.location.search;
    if (open) {
      if (window.location.hash !== "#admin") {
        window.history.replaceState(null, "", `${base}#admin`);
      }
    } else if (window.location.hash === "#admin") {
      window.history.replaceState(null, "", base);
    }
  }, []);

  useEffect(() => {
    const onHashChange = () => {
      setAdminOpen(window.location.hash === "#admin");
    };
    window.addEventListener("hashchange", onHashChange);
    return () => window.removeEventListener("hashchange", onHashChange);
  }, []);

  useEffect(() => {
    void hydrateSession();
  }, [hydrateSession]);

  const esewaHandledRef = useRef(false);
  useEffect(() => {
    if (isHydrating || esewaHandledRef.current) return;
    const params = new URLSearchParams(window.location.search);
    const esewaStatus = params.get("esewa_status");
    const esewaData = params.get("data");
    if (!esewaStatus) return;

    esewaHandledRef.current = true;
    params.delete("esewa_status");
    params.delete("data");
    const nextSearch = params.toString();
    const cleanUrl = `${window.location.pathname}${nextSearch ? `?${nextSearch}` : ""}${window.location.hash}`;
    window.history.replaceState(null, "", cleanUrl);

    if (esewaStatus === "failure") {
      setToast("eSewa payment was cancelled or failed. Your order is still pending.");
      return;
    }

    if (esewaStatus === "success" && esewaData) {
      if (!currentUser) {
        setToast("Please sign in to verify your eSewa payment.");
        return;
      }
      void verifyEsewaPaymentApi(esewaData)
        .then((res) => {
          setToast(`eSewa payment verified for order ${res.order_id.slice(0, 8)} (${res.order_status}).`);
          void queryClient.invalidateQueries({ queryKey: ["orders"] });
          setOrdersOpen(true);
        })
        .catch((err: unknown) => {
          const msg = err instanceof Error ? err.message : "Failed to verify eSewa payment.";
          setToast(msg);
        });
    }
  }, [isHydrating, currentUser, queryClient]);

  useEffect(() => {
    if (cartError) {
      setToast(cartError);
      clearCartError();
    }
  }, [cartError, clearCartError]);

  const { data, isPending, isError, error, refetch } = useQuery({
    queryKey: ["products"],
    queryFn: () => fetchProducts(),
  });

  useEffect(() => {
    if (data && data.length > 0) {
      syncStockFromCatalog(data);
    }
  }, [data, syncStockFromCatalog]);

  const { data: apiCategories } = useQuery({
    queryKey: ["categories"],
    queryFn: async () => (await fetchCategories()) ?? [],
  });

  useEffect(() => {
    if (!toast) return;
    const timer = window.setTimeout(() => setToast(null), 3500);
    return () => window.clearTimeout(timer);
  }, [toast]);

  useEffect(() => {
    if (adminOpen && !isHydrating && currentUser?.role !== "admin") {
      setAdminView(false);
    }
    if (ordersOpen && !isHydrating && !currentUser) {
      setOrdersOpen(false);
    }
  }, [adminOpen, ordersOpen, isHydrating, currentUser, setAdminView]);

  const categories = useMemo(() => {
    const fromProducts = (data ?? []).map((p) => p.category);
    const merged = new Set([...(apiCategories ?? []), ...fromProducts].filter(Boolean));
    return Array.from(merged).sort();
  }, [apiCategories, data]);

  const brands = useMemo(() => {
    const list = (data ?? [])
      .map((p) => p.brand?.trim() ?? "")
      .filter(Boolean);
    return Array.from(new Set(list)).sort();
  }, [data]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    const min = minPrice.trim() ? Number(minPrice) : null;
    const max = maxPrice.trim() ? Number(maxPrice) : null;
    const list = (data ?? []).filter(
      (p) =>
        (!category || p.category === category) &&
        (!brand || (p.brand ?? "").trim() === brand) &&
        (!inStockOnly || getMaxCartQuantity(p) > 0) &&
        (min === null || !Number.isFinite(min) || p.price >= min) &&
        (max === null || !Number.isFinite(max) || p.price <= max) &&
        (!q ||
          p.name.toLowerCase().includes(q) ||
          (p.brand ?? "").toLowerCase().includes(q) ||
          p.description.toLowerCase().includes(q) ||
          p.category.toLowerCase().includes(q)),
    );

    if (sortBy === "price-asc") {
      return [...list].sort((a, b) => a.price - b.price);
    }
    if (sortBy === "price-desc") {
      return [...list].sort((a, b) => b.price - a.price);
    }
    if (sortBy === "newest") {
      return [...list].sort((a, b) => {
        if (a.createdAt && b.createdAt) {
          return new Date(b.createdAt).getTime() - new Date(a.createdAt).getTime();
        }
        return String(b.id).localeCompare(String(a.id), undefined, { numeric: true });
      });
    }
    if (sortBy === "rating") {
      return [...list].sort((a, b) => (b.rating ?? 0) - (a.rating ?? 0));
    }
    return list;
  }, [data, query, category, brand, minPrice, maxPrice, inStockOnly, sortBy]);

  const visibleProducts = useMemo(
    () => filtered.slice(0, visibleLimit),
    [filtered, visibleLimit],
  );

  const closeCart = useCallback(() => {
    setCartOpen(false);
    cartButtonRef.current?.focus();
  }, []);

  const handleCartClick = () => {
    if (cartOpen) {
      closeCart();
    } else {
      setCartOpen(true);
    }
  };

  const handleAddToCart = (product: Product, quantity = 1) => {
    const maxStock = getMaxCartQuantity(product);
    if (maxStock <= 0) {
      setToast(`${product.name} is out of stock.`);
      return;
    }
    const inCart = useCartStore.getState().items.find((i) => i.id === product.id)?.quantity ?? 0;
    if (inCart >= maxStock) {
      setToast(`Only ${maxStock} unit(s) of ${product.name} available in stock.`);
      return;
    }
    addItem(product, quantity);
    setToast(`Added ${product.name} to your bag.`);
  };

  const handleBuyNow = (product: Product, quantity = 1) => {
    const maxStock = getMaxCartQuantity(product);
    if (maxStock <= 0) {
      setToast(`${product.name} is out of stock.`);
      return;
    }
    const inCart = useCartStore.getState().items.find((i) => i.id === product.id)?.quantity ?? 0;
    if (inCart < maxStock) {
      addItem(product, quantity);
    }
    setQuickViewProduct(null);
    setCartOpen(true);
  };

  const handleAuthSuccess = (message: string) => {
    const pending = consumePendingAction();
    if (pending?.type === "checkout") {
      setCartOpen(true);
      setToast("Signed in! Click Buy now to complete your order.");
      return;
    }
    setToast(message);
  };

  const resetFilters = () => {
    setQuery("");
    setCategory("");
    setBrand("");
    setMinPrice("");
    setMaxPrice("");
    setInStockOnly(false);
    setSortBy("featured");
    setVisibleLimit(24);
  };

  const hasActiveFilters = Boolean(
    query.trim() ||
      category ||
      brand ||
      minPrice.trim() ||
      maxPrice.trim() ||
      inStockOnly ||
      sortBy !== "featured",
  );

  const isAdminWorkspace = adminOpen && currentUser?.role === "admin";

  return (
    <div id="top" className="flex min-h-screen flex-col overflow-x-clip bg-white text-[#111827]">
      {!isAdminWorkspace && (
        <Header
          query={query}
          category={category}
          categories={categories}
          products={data}
          onQueryChange={setQuery}
          onCategoryChange={setCategory}
          onQuickView={setQuickViewProduct}
          cartOpen={cartOpen}
          onCartClick={handleCartClick}
          onOpenOrders={() => setOrdersOpen(true)}
          adminView={adminOpen}
          onToggleAdmin={() => {
            setAdminInitialTab("products");
            setAdminView(!adminOpen);
          }}
          cartButtonRef={cartButtonRef}
        />
      )}

      {isAdminWorkspace ? (
        <AdminPanel
          initialTab={adminInitialTab}
          onBackToStore={() => setAdminView(false)}
          onNotify={(msg) => setToast(msg)}
        />
      ) : (
        <>
          <Hero
            products={data}
            onQuickView={setQuickViewProduct}
            onSelectCategory={setCategory}
            onOpenCart={handleCartClick}
          />

          <main id="catalog" className="mx-auto w-full max-w-7xl flex-1 space-y-7 bg-white px-3.5 pb-6 pt-3 sm:space-y-11 sm:px-6 sm:pb-10 sm:pt-4">
            {/* B. Shopping Benefits Strip (flat on white with hairline dividers, matching CG Digital) */}
            <ul
              aria-label="Store benefits"
              className="grid grid-cols-2 gap-x-4 gap-y-2.5 border-b border-[#E5E9F0] pb-4 pt-1 sm:gap-y-3 sm:pb-5 lg:grid-cols-4 lg:divide-x lg:divide-[#E5E9F0]"
            >
              <li className="flex items-center gap-2.5 px-1 sm:px-3 lg:justify-center">
                <CheckIcon className="h-4 w-4 shrink-0 text-[#123C70]" />
                <div className="min-w-0">
                  <p className="truncate text-xs font-semibold text-[#202B3C]">Genuine Products</p>
                  <p className="hidden truncate text-[11px] text-[#687386] sm:block">Quality-verified electronics &amp; gear</p>
                </div>
              </li>
              <li className="flex items-center gap-2.5 px-1 sm:px-3 lg:justify-center">
                <LockIcon className="h-4 w-4 shrink-0 text-[#123C70]" />
                <div className="min-w-0">
                  <p className="truncate text-xs font-semibold text-[#202B3C]">Secure Payments</p>
                  <p className="hidden truncate text-[11px] text-[#687386] sm:block">Cash on Delivery (COD)</p>
                </div>
              </li>
              <li className="flex items-center gap-2.5 px-1 sm:px-3 lg:justify-center">
                <ShieldIcon className="h-4 w-4 shrink-0 text-[#123C70]" />
                <div className="min-w-0">
                  <p className="truncate text-xs font-semibold text-[#202B3C]">Customer Support</p>
                  <p className="hidden truncate text-[11px] text-[#687386] sm:block">Dedicated assistance from Kathmandu</p>
                </div>
              </li>
              <li className="flex items-center gap-2.5 px-1 sm:px-3 lg:justify-center">
                <MapPinIcon className="h-4 w-4 shrink-0 text-[#123C70]" />
                <div className="min-w-0">
                  <p className="truncate text-xs font-semibold text-[#202B3C]">Nepal Delivery</p>
                  <p className="hidden truncate text-[11px] text-[#687386] sm:block">Live distance rates from our hub</p>
                </div>
              </li>
            </ul>

            {data && data.length > 0 && !query && !category && !brand && !minPrice && !maxPrice && !inStockOnly && (
              <Showcase
                products={data}
                onSelectCategory={setCategory}
                onApplyBudget={(min, max) => {
                  setMinPrice(min);
                  setMaxPrice(max);
                }}
                onQuickView={setQuickViewProduct}
                onAddToCart={(prod) => handleAddToCart(prod, 1)}
              />
            )}

            {/* Catalog / Product Listing Section */}
            <section id="all-products" className="scroll-mt-36 space-y-6 border-t border-[#E5E9F0] pt-8">
              <nav aria-label="Catalog breadcrumb" className="flex items-center gap-1.5 text-xs text-[#687386]">
                <button
                  type="button"
                  onClick={resetFilters}
                  className="font-medium text-[#687386] hover:text-[#123C70]"
                >
                  Home
                </button>
                <span aria-hidden="true">/</span>
                <span className="font-semibold text-[#202B3C]">
                  {category || "All Products"}
                </span>
              </nav>

              <div className="flex flex-wrap items-end justify-between gap-4 border-b border-[#E5E9F0] pb-4">
                <div>
                  <h2 className="text-xl font-bold tracking-tight text-[#202B3C] sm:text-2xl">
                    {category ? `${category} products` : "Our products"}
                  </h2>
                  {data && data.length > 0 && (
                    <p role="status" className="mt-1 text-sm text-[#687386]">
                      Showing {visibleProducts.length} of {filtered.length} matching products ({data.length} total)
                    </p>
                  )}
                </div>

                <div className="flex flex-wrap items-center gap-2.5">
                  <button
                    type="button"
                    onClick={() => setMobileFiltersOpen(true)}
                    className="inline-flex items-center gap-1.5 rounded-lg border border-[#E5E9F0] bg-white px-3 py-1.5 text-xs font-semibold text-[#202B3C] hover:border-[#123C70] lg:hidden"
                  >
                    Filters{hasActiveFilters ? " (Active)" : ""}
                  </button>

                  <div
                    role="group"
                    aria-label="Grid density"
                    className="hidden items-center rounded-lg border border-[#E5E9F0] bg-white p-0.5 text-[11px] font-semibold lg:inline-flex"
                  >
                    <button
                      type="button"
                      onClick={() => setGridDensity("comfort")}
                      aria-pressed={gridDensity === "comfort"}
                      className={`rounded-md px-2.5 py-1 transition ${
                        gridDensity === "comfort"
                          ? "bg-[#123C70] text-white"
                          : "text-[#687386] hover:text-[#202B3C]"
                      }`}
                    >
                      3-col
                    </button>
                    <button
                      type="button"
                      onClick={() => setGridDensity("compact")}
                      aria-pressed={gridDensity === "compact"}
                      className={`rounded-md px-2.5 py-1 transition ${
                        gridDensity === "compact"
                          ? "bg-[#123C70] text-white"
                          : "text-[#687386] hover:text-[#202B3C]"
                      }`}
                    >
                      4-col
                    </button>
                  </div>

                  {hasActiveFilters && (
                    <button
                      type="button"
                      onClick={resetFilters}
                      className="text-xs font-semibold text-[#123C70] hover:underline"
                    >
                      Clear active filters
                    </button>
                  )}
                </div>
              </div>

              {hasActiveFilters && (
                <div className="flex flex-wrap items-center gap-2 text-xs">
                  {query.trim() && (
                    <button
                      type="button"
                      onClick={() => setQuery("")}
                      className="inline-flex items-center gap-1.5 rounded-full border border-[#E5E9F0] bg-[#F5F7FA] px-3 py-1 font-medium text-[#202B3C] hover:border-[#123C70]"
                    >
                      <span>Search: &ldquo;{query.trim()}&rdquo;</span>
                      <CloseIcon className="h-3 w-3 text-[#687386]" />
                    </button>
                  )}
                  {category && (
                    <button
                      type="button"
                      onClick={() => setCategory("")}
                      className="inline-flex items-center gap-1.5 rounded-full border border-[#E5E9F0] bg-[#F5F7FA] px-3 py-1 font-medium text-[#202B3C] hover:border-[#123C70]"
                    >
                      <span>Category: {category}</span>
                      <CloseIcon className="h-3 w-3 text-[#687386]" />
                    </button>
                  )}
                  {brand && (
                    <button
                      type="button"
                      onClick={() => setBrand("")}
                      className="inline-flex items-center gap-1.5 rounded-full border border-[#E5E9F0] bg-[#F5F7FA] px-3 py-1 font-medium text-[#202B3C] hover:border-[#123C70]"
                    >
                      <span>Brand: {brand}</span>
                      <CloseIcon className="h-3 w-3 text-[#687386]" />
                    </button>
                  )}
                  {(minPrice.trim() || maxPrice.trim()) && (
                    <button
                      type="button"
                      onClick={() => {
                        setMinPrice("");
                        setMaxPrice("");
                      }}
                      className="inline-flex items-center gap-1.5 rounded-full border border-[#E5E9F0] bg-[#F5F7FA] px-3 py-1 font-medium text-[#202B3C] hover:border-[#123C70]"
                    >
                      <span>
                        Price: {minPrice || "0"} - {maxPrice || "Any"}
                      </span>
                      <CloseIcon className="h-3 w-3 text-[#687386]" />
                    </button>
                  )}
                  {inStockOnly && (
                    <button
                      type="button"
                      onClick={() => setInStockOnly(false)}
                      className="inline-flex items-center gap-1.5 rounded-full border border-[#E5E9F0] bg-[#F5F7FA] px-3 py-1 font-medium text-[#202B3C] hover:border-[#123C70]"
                    >
                      <span>In stock only</span>
                      <CloseIcon className="h-3 w-3 text-[#687386]" />
                    </button>
                  )}
                </div>
              )}

              <div className="grid items-start gap-8 lg:grid-cols-[248px_minmax(0,1fr)] xl:gap-9">
                <aside aria-label="Catalog filters" className="hidden lg:sticky lg:top-36 lg:block">
                  <SearchFilters
                    category={category}
                    brand={brand}
                    sortBy={sortBy}
                    minPrice={minPrice}
                    maxPrice={maxPrice}
                    inStockOnly={inStockOnly}
                    categories={categories}
                    brands={brands}
                    hasActiveFilters={hasActiveFilters}
                    onCategoryChange={setCategory}
                    onBrandChange={setBrand}
                    onSortChange={setSortBy}
                    onMinPriceChange={setMinPrice}
                    onMaxPriceChange={setMaxPrice}
                    onInStockChange={setInStockOnly}
                    onResetFilters={resetFilters}
                  />
                </aside>

                <div className="min-w-0">
                  {isPending && <LoadingState />}

                  {isError && (
                    <ErrorState
                      message={error instanceof Error ? error.message : "Unknown error."}
                      onRetry={() => void refetch()}
                    />
                  )}

                  {data && data.length === 0 && (
                    <EmptyState title="No products available" description="Please check back later." />
                  )}

                  {data && data.length > 0 && (
                    <>
                      {filtered.length === 0 ? (
                        <EmptyState
                          title="No products match your search"
                          description="Try adjusting your filters or clearing your search query."
                          action={
                            <button
                              type="button"
                              onClick={resetFilters}
                              className="rounded-lg bg-[#123C70] px-5 py-2.5 text-sm font-semibold text-white transition hover:bg-[#0E315C] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#123C70]"
                            >
                              Clear filters
                            </button>
                          }
                        />
                      ) : (
                        <>
                          <ul
                            className={`grid grid-cols-2 gap-3 sm:gap-5 ${
                              gridDensity === "compact" ? "lg:grid-cols-4" : "lg:grid-cols-3"
                            }`}
                          >
                            {visibleProducts.map((p) => (
                              <ProductCard
                                key={p.id}
                                product={p}
                                onAddToCart={(prod) => handleAddToCart(prod, 1)}
                                onQuickView={setQuickViewProduct}
                                onNotify={(msg) => setToast(msg)}
                              />
                            ))}
                          </ul>

                          {filtered.length > visibleLimit && (
                            <div className="mt-8 flex justify-center">
                              <button
                                type="button"
                                onClick={() => setVisibleLimit((n) => n + 12)}
                                className="rounded-lg border border-[#123C70] bg-white px-6 py-2.5 text-xs font-bold text-[#123C70] transition hover:bg-[#123C70] hover:text-white"
                              >
                                Load More Products ({filtered.length - visibleLimit} remaining)
                              </button>
                            </div>
                          )}
                        </>
                      )}
                    </>
                  )}
                </div>
              </div>
            </section>

            {data &&
              recentIds.length > 0 &&
              (() => {
                const recentProducts = recentIds
                  .map((id) => data.find((p) => String(p.id) === id))
                  .filter((p): p is Product => Boolean(p))
                  .slice(0, 4);
                if (recentProducts.length === 0) return null;
                return (
                  <section aria-label="Recently viewed products" className="border-t border-slate-100 pt-8">
                    <div className="mb-4 flex items-center justify-between gap-2">
                      <h2 className="text-lg font-bold tracking-tight text-[#111827]">
                        Recently viewed
                      </h2>
                      <button
                        type="button"
                        onClick={clearRecent}
                        className="text-xs font-medium text-slate-400 hover:text-[#111827]"
                      >
                        Clear history
                      </button>
                    </div>
                    <div className="grid grid-cols-2 gap-4 sm:grid-cols-4">
                      {recentProducts.map((item) => (
                        <button
                          key={item.id}
                          type="button"
                          onClick={() => setQuickViewProduct(item)}
                          className="group flex items-center gap-3 rounded-xl border border-slate-200/80 bg-white p-2.5 text-left transition hover:border-slate-300 hover:shadow-xs"
                        >
                          <img
                            src={item.image}
                            alt=""
                            className="h-12 w-12 shrink-0 rounded-lg bg-[#f5f6f8] object-cover"
                          />
                          <div className="min-w-0">
                            <p className="truncate text-xs font-semibold text-[#111827] group-hover:text-[#0e3a73]">
                              {item.name}
                            </p>
                            <p className="mt-0.5 text-xs font-bold text-[#0e3a73]">
                              {formatPrice(item.price)}
                            </p>
                          </div>
                        </button>
                      ))}
                    </div>
                  </section>
                );
              })()}

          </main>
        </>
      )}

      {!isAdminWorkspace && (
        <>
          <Footer
            categories={categories}
            onSelectCategory={(cat) => {
              setAdminView(false);
              setCategory(cat);
            }}
          />

          {/* Sticky Mobile Bottom Navigation Bar */}
          <nav
            aria-label="Mobile quick actions"
            className="fixed bottom-0 inset-x-0 z-30 flex items-center justify-around border-t border-[#e3e9f0] bg-white/95 py-2 backdrop-blur-md md:hidden"
          >
            <button
              type="button"
              onClick={() => {
                setAdminView(false);
                document.getElementById("all-products")?.scrollIntoView?.({ behavior: "smooth" });
              }}
              className="flex flex-col items-center gap-0.5 text-[11px] font-semibold text-[#33465f]"
            >
              <span>Shop</span>
            </button>
            {currentUser && currentUser.role !== "admin" && (
              <button
                type="button"
                onClick={() => setOrdersOpen(true)}
                className="text-[11px] font-semibold text-[#33465f]"
              >
                Orders
              </button>
            )}
            {currentUser?.role !== "admin" && (
              <button
                type="button"
                onClick={handleCartClick}
                aria-label={`Open cart (${cartCount})`}
                className="inline-flex items-center justify-center rounded-lg px-2.5 py-1.5 text-[#123C70]"
              >
                <span className="relative inline-flex items-center justify-center">
                  <CartIcon className="h-5 w-5" />
                  {cartCount > 0 && (
                    <span className="absolute -right-2 -top-2 inline-flex h-[17px] min-w-[18px] items-center justify-center rounded-[5px] bg-[#D11A1A] px-1 text-[10px] font-bold leading-none text-white ring-2 ring-white">
                      {cartCount}
                    </span>
                  )}
                </span>
              </button>
            )}
          </nav>
        </>
      )}

      {cartOpen && (
        <CartDrawer
          products={data}
          onClose={closeCart}
          onViewHistory={() => setOrdersOpen(true)}
          onOrderCompleted={() => {
            void queryClient.invalidateQueries({ queryKey: ["products"] });
            void queryClient.invalidateQueries({ queryKey: ["admin-products"] });
            void queryClient.invalidateQueries({ queryKey: ["admin-dashboard"] });
          }}
        />
      )}

      <OrderHistoryModal
        open={ordersOpen}
        products={data}
        onClose={() => setOrdersOpen(false)}
        onNotify={(msg) => setToast(msg)}
        onOpenCart={() => setCartOpen(true)}
      />

      <QuickViewModal
        product={quickViewProduct}
        allProducts={data}
        onClose={() => setQuickViewProduct(null)}
        onSelectProduct={setQuickViewProduct}
        onSelectCategory={setCategory}
        onAddToCart={handleAddToCart}
        onBuyNow={handleBuyNow}
        onNotify={(msg) => setToast(msg)}
      />

      <AuthModal onSuccess={handleAuthSuccess} />

      {mobileFiltersOpen && (
        <div
          className="fixed inset-0 z-50 flex justify-end bg-[#202B3C]/50 backdrop-blur-xs lg:hidden"
          role="presentation"
          onClick={(e) => {
            if (e.target === e.currentTarget) setMobileFiltersOpen(false);
          }}
        >
          <div
            role="dialog"
            aria-modal="true"
            aria-label="Catalog filter drawer"
            className="flex h-full w-full max-w-xs flex-col bg-white p-5 shadow-2xl overflow-y-auto"
          >
            <div className="mb-4 flex items-center justify-between border-b border-[#E5E9F0] pb-3">
              <h3 className="text-base font-bold text-[#202B3C]">Filter Catalog</h3>
              <button
                type="button"
                onClick={() => setMobileFiltersOpen(false)}
                aria-label="Close filters"
                className="rounded-lg border border-[#E5E9F0] p-1.5 text-[#687386]"
              >
                <CloseIcon className="h-4 w-4" />
              </button>
            </div>
            <SearchFilters
              idPrefix="mobile"
              category={category}
              brand={brand}
              sortBy={sortBy}
              minPrice={minPrice}
              maxPrice={maxPrice}
              inStockOnly={inStockOnly}
              categories={categories}
              brands={brands}
              hasActiveFilters={hasActiveFilters}
              onCategoryChange={setCategory}
              onBrandChange={setBrand}
              onSortChange={setSortBy}
              onMinPriceChange={setMinPrice}
              onMaxPriceChange={setMaxPrice}
              onInStockChange={setInStockOnly}
              onResetFilters={resetFilters}
            />
            <button
              type="button"
              onClick={() => setMobileFiltersOpen(false)}
              className="mt-4 w-full rounded-lg bg-[#123C70] py-2.5 text-sm font-semibold text-white"
            >
              Show {filtered.length} products
            </button>
          </div>
        </div>
      )}

      {data && !adminOpen && <CompareTray products={data} />}

      {data && (
        <CompareModal
          products={data}
          onAddToCart={(prod) => handleAddToCart(prod, 1)}
          onQuickView={setQuickViewProduct}
        />
      )}

      {toast && (
        <div
          role="status"
          aria-live="polite"
          className="fixed bottom-16 left-1/2 z-50 flex -translate-x-1/2 items-center gap-2 rounded-full bg-[#0072bc] px-5 py-2.5 text-xs font-semibold text-white shadow-xl md:bottom-5"
        >
          <CheckIcon className="h-3.5 w-3.5 text-[#ffc72c]" />
          <span>{toast}</span>
        </div>
      )}
    </div>
  );
}
