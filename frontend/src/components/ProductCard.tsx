import { formatPrice } from "../format";
import { getMaxCartQuantity, useCartStore } from "../store/cartStore";
import { useCompareStore } from "../store/compareStore";
import type { Product } from "../types";
import { getEntityHighlight } from "../utils/entityHighlights";
import { CartIcon, StarIcon } from "./Icons";

interface ProductCardProps {
  product: Product;
  onAddToCart: (product: Product) => void;
  onQuickView: (product: Product) => void;
  onNotify?: (message: string) => void;
  /**
   * "catalog" renders semantic <article> + canonical "Add <name> to cart" label.
   * "showcase" renders the exact same card UI inside non-article showcase shelves
   * so main catalog counts and unique accessibility labels stay unambiguous.
   */
  variant?: "catalog" | "showcase";
  listItemClassName?: string;
  rankBadge?: string;
}

export function ProductCard({
  product,
  onAddToCart,
  onQuickView,
  onNotify,
  variant = "catalog",
  listItemClassName = "",
  rankBadge,
}: ProductCardProps) {
  const inCart = useCartStore(
    (s) => s.items.find((i) => String(i.id) === String(product.id))?.quantity ?? 0,
  );
  const decrease = useCartStore((s) => s.decrease);
  const isComparing = useCompareStore((s) =>
    s.compareIds.includes(String(product.id)),
  );
  const toggleCompare = useCompareStore((s) => s.toggleCompare);

  const maxStock = getMaxCartQuantity(product);
  const outOfStock = maxStock <= 0;
  const atMaxInCart = !outOfStock && inCart >= maxStock;
  const headingId =
    variant === "catalog"
      ? `product-${product.id}-name`
      : `showcase-${product.id}-name`;

  const discountPct =
    product.originalPrice && product.originalPrice > product.price
      ? Math.round((1 - product.price / product.originalPrice) * 100)
      : 0;

  const emiMonthly = product.price >= 10000 ? Math.round(product.price / 12) : 0;
  const featureLine =
    product.specs?.[0] ||
    product.colorway ||
    (product.description &&
    !product.description.toLowerCase().startsWith(product.name.toLowerCase())
      ? product.description
      : "");

  const handleCompareClick = () => {
    const res = toggleCompare(product);
    if (res.limitReached) {
      onNotify?.("You can compare up to 3 products at a time.");
    } else if (res.added) {
      onNotify?.(`Added ${product.name} to comparison.`);
    }
  };

  const ContainerTag = variant === "catalog" ? "article" : "div";
  const addAriaLabel =
    variant === "catalog"
      ? `Add ${product.name} to cart`
      : `Quick buy ${product.name}`;
  const viewAriaLabel =
    variant === "catalog"
      ? `Quick view ${product.name}`
      : `View details of ${product.name}`;

  const categoryTint = getEntityHighlight(product.category);

  return (
    <li className={listItemClassName}>
      <ContainerTag
        aria-labelledby={headingId}
        className="group flex h-full flex-col rounded-[14px] border border-[#E3EBF2] bg-[#F5F8FB] p-2.5 transition duration-200 hover:border-[#1167AA]/40 hover:bg-white sm:p-4"
      >
        {/* Image Window with Subtle Interactive Hover Overlay */}
        <div className="relative overflow-hidden rounded-[10px] bg-transparent">
          <button
            type="button"
            onClick={() => onQuickView(product)}
            aria-label={viewAriaLabel}
            className="block aspect-square w-full overflow-hidden focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#1167AA] sm:aspect-[4/3]"
          >
            <img
              src={product.image}
              alt={product.name}
              loading="lazy"
              onError={(e) => {
                if (
                  product.fallbackImage &&
                  e.currentTarget.src !== product.fallbackImage
                ) {
                  e.currentTarget.src = product.fallbackImage;
                }
              }}
              className="h-full w-full object-cover transition duration-300 ease-out group-hover:scale-[1.05]"
            />
          </button>

          {rankBadge ? (
            <span className="pointer-events-none absolute left-2.5 top-2.5 rounded-md bg-[#1167AA] px-2 py-0.5 text-[10px] font-bold text-white shadow-2xs">
              {rankBadge}
            </span>
          ) : discountPct > 0 ? (
            <span className="pointer-events-none absolute left-2.5 top-2.5 rounded-md bg-[#FFC629] px-2 py-0.5 text-[11px] font-bold text-[#0B2239] shadow-2xs">
              -{discountPct}%
            </span>
          ) : product.badge ? (
            <span className="pointer-events-none absolute left-2.5 top-2.5 rounded-md border border-[#DDE7EF] bg-white px-2 py-0.5 text-[10px] font-semibold text-[#1167AA]">
              {product.badge}
            </span>
          ) : product.brand ? (
            <span className="pointer-events-none absolute left-2.5 top-2.5 rounded-full bg-white px-2.5 py-0.5 text-[11px] font-bold text-[#0B2239] shadow-2xs">
              {product.brand}
            </span>
          ) : null}

          <div className="absolute right-2.5 top-2.5 flex items-center gap-1.5">
            {variant === "catalog" && (
              <button
                type="button"
                onClick={handleCompareClick}
                aria-pressed={isComparing}
                aria-label={
                  isComparing
                    ? `Remove ${product.name} from compare`
                    : `Compare ${product.name}`
                }
                className={`rounded-md border px-2 py-0.5 text-[10px] font-semibold transition focus-visible:outline-2 focus-visible:outline-[#1167AA] ${
                  isComparing
                    ? "border-[#1167AA] bg-[#1167AA] text-white opacity-100"
                    : "border-[#E2EAF1] bg-white/95 text-[#607487] opacity-0 hover:text-[#0B2239] group-hover:opacity-100 focus-visible:opacity-100"
                }`}
              >
                {isComparing ? "Comparing" : "Compare"}
              </button>
            )}
          </div>

          <button
            type="button"
            onClick={() => onQuickView(product)}
            tabIndex={-1}
            className="absolute bottom-2.5 left-1/2 -translate-x-1/2 translate-y-1 rounded-full border border-[#E2EAF1] bg-white/95 px-3 py-1 text-[11px] font-semibold text-[#1167AA] opacity-0 shadow-xs backdrop-blur-xs transition duration-200 hover:bg-[#1167AA] hover:text-white group-hover:translate-y-0 group-hover:opacity-100"
          >
            Quick view
          </button>
        </div>

        {/* Body */}
        <div className="flex flex-1 flex-col pt-3.5">
          <div className="flex items-center justify-between gap-2 text-[11px] text-[#607487]">
            <span
              className={`truncate rounded-md px-2 py-0.5 text-[10px] font-semibold ${categoryTint.pill}`}
            >
              {product.brand ? `${product.brand} · ` : ""}
              {product.category}
            </span>
            {product.rating !== undefined && (
              <span className="inline-flex shrink-0 items-center gap-1 font-semibold text-[#0B2239]">
                <StarIcon className="h-3 w-3 text-[#FFC629]" />
                {product.rating.toFixed(1)}
                {product.reviewCount ? (
                  <span className="font-normal text-[#607487]">
                    ({product.reviewCount})
                  </span>
                ) : null}
              </span>
            )}
          </div>

          <h3
            id={headingId}
            className="mt-1.5 min-h-[2.5rem] text-sm font-bold leading-snug text-[#0B2239] sm:mt-2 sm:min-h-[2.75rem] sm:text-[15px]"
          >
            <button
              type="button"
              onClick={() => onQuickView(product)}
              className="line-clamp-2 text-left transition hover:text-[#1167AA]"
            >
              {product.name}
            </button>
          </h3>

          {featureLine ? (
            <p className="mt-0.5 hidden line-clamp-1 text-[11px] text-[#607487] sm:block">
              {featureLine}
            </p>
          ) : emiMonthly > 0 ? (
            <p className="mt-0.5 hidden text-[11px] font-medium text-[#1167AA]/80 sm:block">
              EMI from Rs. {emiMonthly.toLocaleString("en-IN")}/mo
            </p>
          ) : null}

          <div className="mt-auto border-t border-[#F4F7FA] pt-2.5 sm:pt-3">
            <div className="flex items-end justify-between gap-2">
              <div className="min-w-0">
                    <div className="flex flex-wrap items-baseline gap-1 sm:gap-1.5">
                  <span className="text-sm font-bold tracking-tight text-[#0B2239] sm:text-base">
                    {formatPrice(product.price)}
                  </span>
                  {product.originalPrice && (
                    <span className="text-xs text-[#607487] line-through">
                      {formatPrice(product.originalPrice)}
                    </span>
                  )}
                </div>
                {product.taxEnabled && product.taxPercentage !== undefined && (
                  <p className="mt-0.5 text-[10px] font-medium text-[#607487]">
                    {product.priceIncludesTax
                      ? `Incl. ${product.taxPercentage}% ${product.taxType ?? "VAT"}`
                      : `+${product.taxPercentage}% ${product.taxType ?? "VAT"}`}
                  </p>
                )}

                {typeof product.stock === "number" && (
                  <p
                    className={`mt-1 text-[11px] font-medium ${
                      outOfStock
                        ? "text-rose-600"
                        : product.stock <= 5
                          ? "text-amber-700"
                          : "text-[#0F8A4F]"
                    }`}
                  >
                    {outOfStock
                      ? "Out of stock"
                      : product.stock <= 5
                        ? `Only ${product.stock} left`
                        : "In stock"}
                  </p>
                )}
              </div>

              <div className="flex shrink-0 items-center gap-1">
                {variant === "catalog" && inCart > 0 && !outOfStock && !atMaxInCart && (
                  <>
                    <button
                      type="button"
                      onClick={() => decrease(product.id)}
                      aria-label={`Decrease ${product.name} quantity in cart`}
                      className="flex h-8 w-7 items-center justify-center rounded-md border border-[#E2EAF1] bg-white text-xs font-bold text-[#0B2239] transition hover:border-[#1167AA]"
                    >
                      -
                    </button>
                    <span className="min-w-[1rem] text-center text-xs font-bold text-[#0B2239]">
                      {inCart}
                    </span>
                  </>
                )}

                <button
                  type="button"
                  disabled={outOfStock || atMaxInCart}
                  onClick={() => onAddToCart(product)}
                  aria-label={addAriaLabel}
                  className={
                    outOfStock || atMaxInCart
                      ? "shrink-0 cursor-not-allowed rounded-full bg-[#E9EBEE] px-3 py-1.5 text-[11px] font-semibold text-[#607487]"
                      : "inline-flex h-10 items-center justify-center gap-1.5 rounded-full bg-[#1167AA] px-3.5 text-xs font-semibold text-white transition hover:bg-[#064C7B] active:scale-95 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#1167AA]"
                  }
                >
                  {outOfStock ? (
                    "Out of stock"
                  ) : atMaxInCart ? (
                    `Max in cart (${inCart}/${maxStock})`
                  ) : inCart > 0 && variant === "catalog" ? (
                    "+"
                  ) : (
                    <>
                      <CartIcon className="h-3.5 w-3.5" />
                      <span className="hidden sm:inline">Add</span>
                    </>
                  )}
                </button>
              </div>
            </div>
          </div>
        </div>
      </ContainerTag>
    </li>
  );
}
