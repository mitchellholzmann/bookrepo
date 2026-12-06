const moment = new Intl.DateTimeFormat('en-GB', { dateStyle: 'medium', timeStyle: 'short' });

const day = new Intl.DateTimeFormat('en-GB', { dateStyle: 'medium' });

export function formatDate(iso: string) {
    return day.format(new Date(iso));
}

export function formatMoment(iso: string) {
    return moment.format(new Date(iso));
}

/** The value a `datetime-local` input shows for a moment, in the time zone of the browser. */
export function toLocalInput(date: Date) {
    const shifted = new Date(date.getTime() - date.getTimezoneOffset() * 60_000);

    return shifted.toISOString().slice(0, 16);
}

/** The moment a `datetime-local` value stands for, written with a UTC offset as the server expects. */
export function fromLocalInput(value: string) {
    const date = new Date(value);

    return Number.isNaN(date.getTime()) ? '' : date.toISOString().replace(/\.\d{3}Z$/, 'Z');
}
