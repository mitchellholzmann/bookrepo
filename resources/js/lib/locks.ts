import { formatDate } from './dates';

/**
 * What keeps a reader from opening a chapter: a moment to wait for, a number of chapters that
 * must come out first, or a tier the chapter is kept for.
 */
export type Lock = { until: string } | { chapters_to_go: number } | { tier: string };

/** A short note for a list of chapters. */
export function lockNote(lock: Lock) {
    return 'tier' in lock ? `For the tier ${lock.tier}` : `Opens ${opensWhen(lock)}`;
}

/** A sentence about a closed chapter. */
export function lockSentence(lock: Lock) {
    return 'tier' in lock ? `It is kept for readers with the tier ${lock.tier}.` : `It opens ${opensWhen(lock)}.`;
}

function opensWhen(lock: { until: string } | { chapters_to_go: number }) {
    if ('until' in lock) {
        return `on ${formatDate(lock.until)}`;
    }

    return lock.chapters_to_go === 1
        ? 'when the next chapter is out'
        : `when ${lock.chapters_to_go} more chapters are out`;
}
