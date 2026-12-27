import { useMemo, useRef, useState } from "react";
import { Barcode, Camera, Package, Plus, Search } from "lucide-react";
import type { Product } from "../types/ledger";
import { formatINR } from "../lib/tax";

interface ProductSearchPanelProps {
  products: Product[];
  onAddToCart: (product: Product) => void;
  onOpenCameraScanner?: () => void;
}

export function ProductSearchPanel({
  products,
  onAddToCart,
  onOpenCameraScanner,
}: ProductSearchPanelProps) {
  const [query, setQuery] = useState("");
  const [selectedCategory, setSelectedCategory] = useState("All");
  const [scanFeedback, setScanFeedback] = useState<string | null>(null);
  const inputRef = useRef<HTMLInputElement>(null);

  const categories = useMemo(() => {
    const unique = Array.from(new Set(products.map((p) => p.category))).sort();
    return ["All", ...unique];
  }, [products]);

  const filteredProducts = useMemo(() => {
    const q = query.trim().toLowerCase();
    return products.filter((p) => {
      const matchesCat =
        selectedCategory === "All" || p.category === selectedCategory;
      if (!matchesCat) return false;
      if (!q) return true;
      return (
        p.name.toLowerCase().includes(q) ||
        p.sku.toLowerCase().includes(q) ||
        (p.barcode && p.barcode.toLowerCase().includes(q)) ||
        p.hsn_code.toLowerCase().includes(q)
      );
    });
  }, [products, query, selectedCategory]);

  function handleKeyDown(e: React.KeyboardEvent<HTMLInputElement>) {
    if (e.key !== "Enter") return;
    const q = query.trim().toLowerCase();
    if (!q) return;

    const exact = products.find(
      (p) =>
        p.barcode?.toLowerCase() === q || p.sku.toLowerCase() === q
    );
    const match = exact || (filteredProducts.length === 1 ? filteredProducts[0] : null);
    if (match) {
      e.preventDefault();
      onAddToCart(match);
      setQuery("");
      setScanFeedback(`Added ${match.name}`);
      window.setTimeout(() => setScanFeedback(null), 1800);
      inputRef.current?.focus();
    }
  }

  return (
    <section className="flex flex-col rounded-xl border border-slate-200 bg-white shadow-xs overflow-hidden min-h-0">
      <div className="border-b border-slate-100 p-4 space-y-3">
        <div className="flex items-center justify-between gap-2">
          <h2 className="text-sm font-semibold text-slate-900 flex items-center gap-2">
            <Barcode className="h-4 w-4 text-indigo-600" />
            Barcode / Item Search
          </h2>
          <div className="flex items-center gap-2">
            {scanFeedback && (
              <span className="rounded-full bg-emerald-50 border border-emerald-200 px-2.5 py-0.5 text-xs font-medium text-emerald-700">
                {scanFeedback}
              </span>
            )}
            {onOpenCameraScanner && (
              <button
                type="button"
                onClick={onOpenCameraScanner}
                className="inline-flex items-center gap-1.5 rounded-lg bg-indigo-600 px-2.5 py-1 text-xs font-semibold text-white hover:bg-indigo-700 cursor-pointer"
              >
                <Camera className="h-3.5 w-3.5" />
                Scan
              </button>
            )}
          </div>
        </div>

        <div className="relative">
          <Search className="pointer-events-none absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-slate-400" />
          <input
            ref={inputRef}
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={handleKeyDown}
            placeholder="Scan barcode or search by name, SKU, HSN... (Enter to add)"
            className="w-full rounded-lg border border-slate-200 bg-slate-50 py-2.5 pl-9 pr-3 text-sm text-slate-900 placeholder:text-slate-400 focus:border-indigo-500 focus:bg-white focus:outline-none focus:ring-2 focus:ring-indigo-500/15"
            autoFocus
          />
        </div>

        <div className="flex flex-wrap gap-1.5">
          {categories.map((cat) => (
            <button
              key={cat}
              type="button"
              onClick={() => setSelectedCategory(cat)}
              className={`rounded-full px-2.5 py-1 text-xs font-medium transition cursor-pointer ${
                selectedCategory === cat
                  ? "bg-indigo-600 text-white"
                  : "bg-slate-100 text-slate-600 hover:bg-slate-200"
              }`}
            >
              {cat}
            </button>
          ))}
        </div>
      </div>

      <div className="flex-1 overflow-y-auto p-3">
        {filteredProducts.length === 0 ? (
          <div className="flex flex-col items-center justify-center py-14 text-center text-slate-400">
            <Package className="h-8 w-8 mb-2 stroke-[1.5]" />
            <p className="text-sm font-medium text-slate-600">No items match your search</p>
            <p className="text-xs mt-0.5">Try scanning a barcode or clearing the filter.</p>
          </div>
        ) : (
          <div className="grid grid-cols-1 sm:grid-cols-2 xl:grid-cols-3 gap-2.5">
            {filteredProducts.map((product) => {
              const isLow = product.stock_qty <= product.reorder_level;
              const isOut = product.stock_qty <= 0;
              return (
                <button
                  key={product.id}
                  type="button"
                  disabled={isOut}
                  onClick={() => onAddToCart(product)}
                  className={`group flex flex-col justify-between rounded-lg border p-3 text-left transition ${
                    isOut
                      ? "border-slate-100 bg-slate-50 opacity-60 cursor-not-allowed"
                      : "border-slate-200 bg-white hover:border-indigo-300 hover:shadow-xs cursor-pointer"
                  }`}
                >
                  <div>
                    <div className="flex items-start justify-between gap-2">
                      <span className="text-[11px] font-mono text-slate-500">
                        {product.sku}
                      </span>
                      <span
                        className={`rounded px-1.5 py-0.5 text-[10px] font-semibold ${
                          isOut
                            ? "bg-rose-100 text-rose-700"
                            : isLow
                              ? "bg-amber-100 text-amber-800"
                              : "bg-slate-100 text-slate-600"
                        }`}
                      >
                        {product.stock_qty} {product.unit}
                      </span>
                    </div>
                    <h3 className="mt-1.5 text-sm font-medium leading-snug text-slate-900 line-clamp-2">
                      {product.name}
                    </h3>
                    <div className="mt-1 flex items-center gap-2 text-[11px] text-slate-500">
                      <span>HSN {product.hsn_code}</span>
                      <span>·</span>
                      <span>GST {product.gst_rate}%</span>
                    </div>
                  </div>

                  <div className="mt-3 flex items-center justify-between pt-2 border-t border-slate-100">
                    <span className="text-sm font-semibold text-slate-900">
                      {formatINR(product.unit_price)}
                    </span>
                    <span className="inline-flex h-6 w-6 items-center justify-center rounded-md bg-indigo-50 text-indigo-600 group-hover:bg-indigo-600 group-hover:text-white transition">
                      <Plus className="h-3.5 w-3.5" />
                    </span>
                  </div>
                </button>
              );
            })}
          </div>
        )}
      </div>
    </section>
  );
}
