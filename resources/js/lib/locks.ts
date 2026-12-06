import { formatDate } from './dates';

/** What keeps a reader from opening a chapter: a moment to wait for, or a number of chapters that must come out first. */
export type Lock = { until: string } | { chapters_to_go: number };

export function opensWhen(lock: Lock) {
    if ('until' in lock) {
        return `on ${formatDate(lock.until)}`;
    }

    return lock.chapters_to_go === 1
        ? 'when the next chapter is out'
        : `when ${lock.chapters_to_go} more chapters are out`;
}
