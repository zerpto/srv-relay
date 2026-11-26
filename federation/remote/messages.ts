import type { ExtensionLocale } from "@zerpto/ui/extension";

const en = {
  title: "Relay",
  description: "Messages, webhooks and files exchanged with the outside world.",
  emptyTitle: "No screens yet",
  emptyBody: "Relay screens will appear here.",
  back: "Back to Relay",
  notFoundTitle: "Page not found",
  notFoundBody: "This address doesn't match any page.",
};

export type Messages = typeof en;

const id: Messages = {
  title: "Relay",
  description: "Pesan, webhook, dan berkas yang dipertukarkan dengan pihak luar.",
  emptyTitle: "Belum ada halaman",
  emptyBody: "Halaman Relay akan muncul di sini.",
  back: "Kembali ke Relay",
  notFoundTitle: "Halaman tidak ditemukan",
  notFoundBody: "Alamat ini tidak cocok dengan halaman mana pun.",
};

export const messages: Record<ExtensionLocale, Messages> = { en, id };
