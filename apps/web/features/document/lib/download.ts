/**
 * Let the browser download bytes as a file. Nothing is uploaded — the file is created locally.
 */
export function downloadPdf(bytes: Uint8Array, fileName: string): void {
    const blob = new Blob([bytes as Uint8Array<ArrayBuffer>], {
        type: "application/pdf",
    });

    const url = URL.createObjectURL(blob);

    const link = document.createElement("a");
    link.href = url;
    link.download = fileName;
    link.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
}
