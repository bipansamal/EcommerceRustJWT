import { useEffect, useMemo, useRef, useState, type RefObject } from "react";
import { formatPrice } from "../format";
import { useAuthStore } from "../store/authStore";
import { DEFAULT_CART_NAME, selectCount, useCartStore } from "../store/cartStore";
import { useOrderStore } from "../store/orderStore";
import type { Product } from "../types";
import { ArrowRightIcon, CartIcon, CloseIcon, SearchIcon, UserIcon } from "./Icons";

interface HeaderProps {
  query: string;
  category: string;
  categories: string[];
  products?: Product[];
  onQueryChange: (value: string) => void;
  onCategoryChange: (value: string) => void;
  onQuickView?: (product: Product) => void;
  cartOpen: boolean;
  onCartClick: () => void;
  onOpenOrders?: () => void;
  adminView?: boolean;
  onToggleAdmin?: () => void;
  cartButtonRef: RefObject<HTMLButtonElement | null>;
}

/** CG Digital-inspired storefront header: white bar, pill search, navy search button, yellow CTA. */
export function Header({
  query,
  category,
  categories,
  products = [],
  onQueryChange,
  onCategoryChange,
  onQuickView,
  cartOpen,
  onCartClick,
  onOpenOrders,
  adminView = false,
  onToggleAdmin,
  cartButtonRef,
}: HeaderProps) {
  const count = useCartStore(selectCount);
  const cartName = useCartStore((s) => s.cartName);
  const orderCount = useOrderStore((s) => s.orders.length);
  const currentUser = useAuthStore((s) => s.currentUser);
  const openAuthModal = useAuthStore((s) => s.openAuthModal);
  const signOut = useAuthStore((s) => s.signOut);

  const [suggestionsOpen, setSuggestionsOpen] = useState(false);
  const [highlightedIndex, setHighlightedIndex] = useState(-1);
  const [mobileMenuOpen, setMobileMenuOpen] = useState(false);
  const searchBoxRef = useRef<HTMLDivElement>(null);
  const searchInputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    const onPointerDown = (e: MouseEvent) => {
      if (searchBoxRef.current && !searchBoxRef.current.contains(e.target as Node)) {
        setSuggestionsOpen(false);
      }
    };
    const onGlobalKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        searchInputRef.current?.focus();
        setSuggestionsOpen(true);
      }
      if (e.key === "Escape") {
        setSuggestionsOpen(false);
        setMobileMenuOpen(false);
      }
    };
    document.addEventListener("mousedown", onPointerDown);
    document.addEventListener("keydown", onGlobalKeyDown);
    return () => {
      document.removeEventListener("mousedown", onPointerDown);
      document.removeEventListener("keydown", onGlobalKeyDown);
    };
  }, []);

  const trimmedQuery = query.trim().toLowerCase();

  const matchingCategories = useMemo(
    () => (trimmedQuery ? categories.filter((c) => c.toLowerCase().includes(trimmedQuery)).slice(0, 3) : []),
    [categories, trimmedQuery],
  );

  const matchingProducts = useMemo(() => {
    if (!trimmedQuery) return [];
    const startsWith: Product[] = [];
    const contains: Product[] = [];
    for (const p of products) {
      if (p.name.toLowerCase().startsWith(trimmedQuery)) startsWith.push(p);
      else if (
        p.name.toLowerCase().includes(trimmedQuery) ||
        p.category.toLowerCase().includes(trimmedQuery) ||
        (p.sku ?? "").toLowerCase().includes(trimmedQuery) ||
        p.description.toLowerCase().includes(trimmedQuery)
      ) contains.push(p);
    }
    return [...startsWith, ...contains].slice(0, 6);
  }, [products, trimmedQuery]);

  useEffect(() => setHighlightedIndex(-1), [trimmedQuery]);

  const showDropdown = suggestionsOpen && trimmedQuery.length > 0;
  const cartAriaLabel = `Cart, ${count} ${count === 1 ? "item" : "items"}`;

  const showCatalog = () =>
    document.getElementById("all-products")?.scrollIntoView?.({ behavior: "smooth" }) ??
    document.getElementById("catalog")?.scrollIntoView?.({ behavior: "smooth" });

  const handleSelectProductOption = (product: Product) => {
    setSuggestionsOpen(false);
    if (onQuickView) onQuickView(product);
    else {
      onQueryChange(product.name);
      showCatalog();
    }
  };

  const handleSearchKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (!showDropdown) return;
    if (e.key === "Escape") {
      setSuggestionsOpen(false);
      return;
    }
    if (matchingProducts.length === 0) return;
    if (e.key === "ArrowDown") {
      e.preventDefault();
      setHighlightedIndex((idx) => (idx + 1) % matchingProducts.length);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setHighlightedIndex((idx) => (idx <= 0 ? matchingProducts.length - 1 : idx - 1));
    } else if (e.key === "Enter" && highlightedIndex >= 0) {
      e.preventDefault();
      const chosen = matchingProducts[highlightedIndex];
      if (chosen) handleSelectProductOption(chosen);
    }
  };

  return (
    <div className="sticky top-0 z-30 bg-white shadow-[0_1px_0_0_#E6ECF3]">
      <header>
        <div className="mx-auto flex max-w-[1320px] items-center gap-2.5 px-4 py-3 sm:gap-4 sm:px-6 lg:gap-5">
          {/* CG Digital style wordmark */}
          <a
            href="#top"
            onClick={() => onCategoryChange("")}
            aria-label="CG Digital home"
            className="flex shrink-0 items-center gap-1.5"
          >
            <span className="text-[22px] font-black tracking-[-0.06em] text-[#0E3C7A] sm:text-[27px]">CG</span>
            <span aria-hidden="true" className="h-6 w-px bg-[#0E3C7A]/45 sm:h-7" />
            <span className="text-[13px] font-bold tracking-[0.02em] text-[#1167AA] sm:text-[15px]">DIGITAL</span>
          </a>

          {/* Rounded light-gray search with navy circular submit */}
          <div ref={searchBoxRef} className="relative min-w-0 flex-1">
            <form
              onSubmit={(e) => {
                e.preventDefault();
                setSuggestionsOpen(false);
                showCatalog();
              }}
              className="flex h-11 w-full items-center rounded-full bg-[#F1F4F8] pl-4 pr-1 transition focus-within:ring-2 focus-within:ring-[#0E3C7A]/25"
            >
              <input
                ref={searchInputRef}
                type="search"
                aria-label="Search products"
                aria-autocomplete="list"
                aria-expanded={showDropdown}
                value={query}
                onFocus={() => setSuggestionsOpen(true)}
                onKeyDown={handleSearchKeyDown}
                onChange={(e) => {
                  onQueryChange(e.target.value);
                  setSuggestionsOpen(true);
                }}
                placeholder="Search TV, AC, fridge..."
                className="min-w-0 flex-1 bg-transparent text-[14px] text-[#17212F] placeholder:text-[#7A8798] outline-none"
              />
              <button
                type="submit"
                aria-label="Search"
                className="flex h-9 w-9 shrink-0 items-center justify-center rounded-full bg-[#0E3C7A] text-white transition hover:bg-[#0A2F63]"
              >
                <SearchIcon className="h-4 w-4" />
              </button>
            </form>

            {showDropdown && (
              <div
                role="listbox"
                aria-label="Search suggestions"
                className="absolute left-0 right-0 top-full z-50 mt-2 overflow-hidden rounded-2xl border border-[#E6ECF3] bg-white shadow-xl"
              >
                {matchingCategories.length > 0 && (
                  <div className="flex flex-wrap items-center gap-1.5 border-b border-[#E6ECF3] bg-[#F8FAFC] px-4 py-2.5">
                    <span className="text-[11px] font-semibold uppercase tracking-wide text-[#7A8798]">Categories:</span>
                    {matchingCategories.map((cat) => (
                      <button
                        key={cat}
                        type="button"
                        onClick={() => {
                          onCategoryChange(cat);
                          onQueryChange("");
                          setSuggestionsOpen(false);
                          showCatalog();
                        }}
                        className="rounded-full border border-[#E6ECF3] bg-white px-2.5 py-1 text-xs font-medium text-[#17212F] hover:border-[#0E3C7A]"
                      >
                        {cat}
                      </button>
                    ))}
                  </div>
                )}

                {matchingProducts.length === 0 ? (
                  <p className="px-4 py-3 text-xs text-[#7A8798]">No quick suggestions for &ldquo;{query.trim()}&rdquo;.</p>
                ) : (
                  <ul className="max-h-72 divide-y divide-[#E6ECF3] overflow-y-auto">
                    {matchingProducts.map((product, index) => (
                      <li key={product.id} role="option" aria-selected={index === highlightedIndex}>
                        <button
                          type="button"
                          onClick={() => handleSelectProductOption(product)}
                          className={`flex w-full items-center gap-3 px-4 py-2.5 text-left transition ${
                            index === highlightedIndex ? "bg-[#F1F4F8]" : "hover:bg-[#F8FAFC]"
                          }`}
                        >
                          <img src={product.image} alt="" className="h-11 w-11 shrink-0 rounded-lg bg-[#F1F4F8] object-cover" />
                          <div className="min-w-0 flex-1">
                            <p className="truncate text-sm font-medium text-[#17212F]">{product.name}</p>
                            <p className="text-[11px] text-[#7A8798]">{product.category}</p>
                          </div>
                          <span className="shrink-0 text-xs font-semibold text-[#0E3C7A]">{formatPrice(product.price)}</span>
                        </button>
                      </li>
                    ))}
                  </ul>
                )}

                <button
                  type="button"
                  onClick={() => {
                    setSuggestionsOpen(false);
                    showCatalog();
                  }}
                  className="flex w-full items-center justify-between border-t border-[#E6ECF3] bg-[#F8FAFC] px-4 py-2.5 text-xs font-semibold text-[#0E3C7A] hover:bg-[#EEF2F7]"
                >
                  <span>View all results for &ldquo;{query.trim()}&rdquo;</span>
                  <ArrowRightIcon className="h-3.5 w-3.5" />
                </button>
              </div>
            )}
          </div>

          {/* Yellow "Find my product" pill (CG Digital signature CTA) */}
          <button
            type="button"
            onClick={() => {
              setSuggestionsOpen(false);
              showCatalog();
            }}
            className="hidden h-11 shrink-0 items-center gap-1.5 rounded-full bg-[#FFC62A] px-5 text-[13px] font-bold text-[#17212F] transition hover:bg-[#F5B81E] lg:inline-flex"
          >
            <svg viewBox="0 0 24 24" fill="currentColor" className="h-4 w-4" aria-hidden="true">
              <path d="m12 2 1.9 5.6L19.5 9.5l-5.6 1.9L12 17l-1.9-5.6L4.5 9.5l5.6-1.9L12 2ZM19 15l.9 2.6L22.5 18.5l-2.6.9L19 22l-.9-2.6-2.6-.9 2.6-.9L19 15Z" />
            </svg>
            <span>Find my product</span>
          </button>

          {/* Account / orders / admin / cart / menu */}
          <div className="flex shrink-0 items-center gap-0.5 sm:gap-1.5">
            {currentUser ? (
              <div className="flex items-center gap-0.5 sm:gap-1">
                <div className="hidden items-center gap-1.5 rounded-full bg-[#F1F4F8] py-1 pl-1 pr-2.5 xl:flex">
                  <span className="flex h-7 w-7 items-center justify-center rounded-full bg-[#0E3C7A] text-[11px] font-bold text-white">
                    {currentUser.name.split(" ").filter(Boolean).slice(0, 2).map((p) => p[0]?.toUpperCase() ?? "").join("")}
                  </span>
                  <span className="max-w-[90px] truncate text-xs font-semibold text-[#17212F]">{currentUser.name}</span>
                </div>
                {onOpenOrders && currentUser.role !== "admin" && (
                  <button
                    type="button"
                    onClick={onOpenOrders}
                    className="hidden rounded-full px-2.5 py-2 text-xs font-medium text-[#0E3C7A] hover:bg-[#F1F4F8] sm:inline-flex"
                  >
                    Orders{orderCount > 0 ? ` (${orderCount})` : ""}
                  </button>
                )}
                {currentUser.role === "admin" && onToggleAdmin && (
                  <button
                    type="button"
                    onClick={onToggleAdmin}
                    aria-pressed={adminView}
                    className={`rounded-full px-3 py-1.5 text-xs font-semibold transition ${
                      adminView
                        ? "bg-[#0E3C7A] text-white"
                        : "border border-[#D6E0EC] text-[#0E3C7A] hover:bg-[#F1F4F8]"
                    }`}
                  >
                    {adminView ? "Storefront" : "Admin Panel"}
                  </button>
                )}
                <button
                  type="button"
                  onClick={signOut}
                  className="hidden rounded-full px-2.5 py-2 text-xs font-medium text-[#607487] hover:bg-[#F1F4F8] sm:inline-flex"
                >
                  Sign out
                </button>
              </div>
            ) : (
              <button
                type="button"
                onClick={() => openAuthModal({ mode: "signin" })}
                aria-label="Sign in"
                className="flex h-10 w-10 items-center justify-center rounded-full text-[#17212F] transition hover:bg-[#F1F4F8]"
              >
                <UserIcon className="h-5 w-5" />
              </button>
            )}

            {currentUser?.role !== "admin" && (
              <button
                ref={cartButtonRef}
                type="button"
                onClick={onCartClick}
                aria-expanded={cartOpen}
                aria-controls="cart-drawer"
                aria-label={cartAriaLabel}
                className="relative flex h-10 w-10 items-center justify-center rounded-full text-[#17212F] transition hover:bg-[#F1F4F8]"
              >
                <CartIcon className="h-5 w-5" />
                {count > 0 && (
                  <span
                    aria-hidden="true"
                    className="absolute -right-0.5 -top-0.5 inline-flex h-[18px] min-w-[18px] items-center justify-center rounded-full bg-[#E02323] px-1 text-[10px] font-bold leading-none text-white ring-2 ring-white"
                  >
                    {count}
                  </span>
                )}
                {cartName !== DEFAULT_CART_NAME && (
                  <span className="sr-only">{cartName}</span>
                )}
              </button>
            )}

            <button
              type="button"
              onClick={() => setMobileMenuOpen((v) => !v)}
              aria-expanded={mobileMenuOpen}
              aria-label="Toggle menu"
              className="flex h-10 w-10 items-center justify-center rounded-full text-[#17212F] transition hover:bg-[#F1F4F8]"
            >
              {mobileMenuOpen ? (
                <CloseIcon className="h-5 w-5" />
              ) : (
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" className="h-5 w-5" aria-hidden="true">
                  <path d="M4 7h16M4 12h16M4 17h16" />
                </svg>
              )}
            </button>
          </div>
        </div>
      </header>

      {/* Clean white category navigation row */}
      <nav aria-label="Departments" className="hidden border-t border-[#EEF2F6] md:block">
        <div className="mx-auto flex max-w-[1320px] items-center gap-6 overflow-x-auto px-6 py-2">
          {["", ...categories].map((c) => {
            const active = category === c;
            return (
              <button
                key={c}
                type="button"
                aria-pressed={active}
                onClick={() => {
                  onCategoryChange(c);
                  showCatalog();
                }}
                className={`shrink-0 border-b-2 pb-1 text-[13px] font-medium transition ${
                  active
                    ? "border-[#0E3C7A] font-bold text-[#0E3C7A]"
                    : "border-transparent text-[#4B586B] hover:text-[#0E3C7A]"
                }`}
              >
                {c || "All Products"}
              </button>
            );
          })}
        </div>
      </nav>

      {/* Mobile drawer */}
      {mobileMenuOpen && (
        <nav aria-label="Mobile departments" className="border-t border-[#EEF2F6] bg-white px-4 py-3 md:hidden">
          <div className="flex flex-wrap gap-2">
            {["", ...categories].map((c) => (
              <button
                key={c}
                type="button"
                onClick={() => {
                  onCategoryChange(c);
                  setMobileMenuOpen(false);
                  showCatalog();
                }}
                className={`rounded-full px-3.5 py-2 text-xs font-semibold ${
                  category === c ? "bg-[#0E3C7A] text-white" : "bg-[#F1F4F8] text-[#17212F]"
                }`}
              >
                {c || "All Products"}
              </button>
            ))}
          </div>
          {currentUser && currentUser.role !== "admin" && onOpenOrders && (
            <button
              type="button"
              onClick={() => {
                setMobileMenuOpen(false);
                onOpenOrders();
              }}
              className="mt-3 rounded-full bg-[#FFC62A] px-4 py-2 text-xs font-bold text-[#17212F]"
            >
              My Orders{orderCount > 0 ? ` (${orderCount})` : ""}
            </button>
          )}
          {currentUser && (
            <button
              type="button"
              onClick={() => {
                setMobileMenuOpen(false);
                signOut();
              }}
              className="ml-2 mt-3 rounded-full border border-[#D6E0EC] px-4 py-2 text-xs font-semibold text-[#4B586B]"
            >
              Sign out
            </button>
          )}
        </nav>
      )}
    </div>
  );
}
