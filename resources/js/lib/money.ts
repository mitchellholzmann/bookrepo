/** An amount in cents as text, such as $5.00. */
export function formatMoney(cents: number, currency: string) {
    return new Intl.NumberFormat('en', { style: 'currency', currency }).format(cents / 100);
}

/** An amount in cents the way it is typed into a form, such as 5.00. */
export function toAmountInput(cents: number | null) {
    return cents === null ? '' : (cents / 100).toFixed(2);
}
