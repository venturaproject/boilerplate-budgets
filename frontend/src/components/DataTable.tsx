import { flexRender, type Table as TanStackTable } from "@tanstack/react-table";
import { ArrowDown, ArrowUp, ArrowUpDown, ChevronLeft, ChevronRight, ChevronsLeft, ChevronsRight } from "lucide-react";
import { useI18n } from "../i18n";
import { Button } from "./ui/button";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "./ui/select";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "./ui/table";

export function DataTable<T>({ table, emptyMessage, tableClassName }: {
  table: TanStackTable<T>;
  emptyMessage: string;
  tableClassName?: string;
}) {
  const { t } = useI18n();
  const pageCount = Math.max(1, table.getPageCount());
  const currentPage = table.getState().pagination.pageIndex + 1;
  const total = table.getRowCount();

  return <div className="grid gap-3">
    <Table className={tableClassName}>
      <TableHeader>
        {table.getHeaderGroups().map((group) => <TableRow key={group.id}>
          {group.headers.map((header) => <TableHead key={header.id} aria-sort={
            header.column.getIsSorted() === "asc" ? "ascending" :
              header.column.getIsSorted() === "desc" ? "descending" : "none"
          }>
            {header.isPlaceholder ? null : header.column.getCanSort() ? (
              <Button type="button" variant="ghost" size="sm" className="-ml-3 h-8 px-3" onClick={() => header.column.toggleSorting()}>
                {flexRender(header.column.columnDef.header, header.getContext())}
                {header.column.getIsSorted() === "asc" ? <ArrowUp /> : header.column.getIsSorted() === "desc" ? <ArrowDown /> : <ArrowUpDown />}
              </Button>
            ) : flexRender(header.column.columnDef.header, header.getContext())}
          </TableHead>)}
        </TableRow>)}
      </TableHeader>
      <TableBody>
        {table.getRowModel().rows.length === 0 ? (
          <TableRow><TableCell colSpan={table.getVisibleLeafColumns().length} className="h-24 text-center text-zinc-500">{emptyMessage}</TableCell></TableRow>
        ) : table.getRowModel().rows.map((row) => <TableRow key={row.id}>
          {row.getVisibleCells().map((cell) => <TableCell key={cell.id}>{flexRender(cell.column.columnDef.cell, cell.getContext())}</TableCell>)}
        </TableRow>)}
      </TableBody>
    </Table>
    <div className="flex flex-col items-center justify-between gap-3 border-t border-zinc-200 pt-3 text-xs text-zinc-500 sm:flex-row">
      <div className="flex items-center gap-2">
        <span>{t("rowsPerPage")}</span>
        <Select value={String(table.getState().pagination.pageSize)} onValueChange={(value) => table.setPageSize(Number(value))}>
          <SelectTrigger className="h-8 w-[76px]" aria-label={t("rowsPerPage")}><SelectValue /></SelectTrigger>
          <SelectContent>
            {[10, 25, 50, 100].map((size) => <SelectItem key={size} value={String(size)}>{size}</SelectItem>)}
          </SelectContent>
        </Select>
        <span>{total} {t("results")}</span>
      </div>
      <div className="flex items-center gap-3">
        <span>{t("page")} {currentPage} / {pageCount}</span>
        <div className="flex gap-1">
          <Button type="button" variant="outline" size="icon" className="size-8" aria-label={t("firstPage")} onClick={() => table.setPageIndex(0)} disabled={!table.getCanPreviousPage()}><ChevronsLeft /></Button>
          <Button type="button" variant="outline" size="icon" className="size-8" aria-label={t("previousPage")} onClick={() => table.previousPage()} disabled={!table.getCanPreviousPage()}><ChevronLeft /></Button>
          <Button type="button" variant="outline" size="icon" className="size-8" aria-label={t("nextPage")} onClick={() => table.nextPage()} disabled={!table.getCanNextPage()}><ChevronRight /></Button>
          <Button type="button" variant="outline" size="icon" className="size-8" aria-label={t("lastPage")} onClick={() => table.setPageIndex(pageCount - 1)} disabled={!table.getCanNextPage()}><ChevronsRight /></Button>
        </div>
      </div>
    </div>
  </div>;
}
