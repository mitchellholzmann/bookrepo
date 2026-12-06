import { formatMoment } from './dates';

export type PublishState = 'draft' | 'scheduled' | 'published';

export function publishStateLabel(state: PublishState, publishedAt: string | null) {
    if (state === 'draft' || !publishedAt) {
        return 'Draft';
    }

    return state === 'scheduled'
        ? `Scheduled for ${formatMoment(publishedAt)}`
        : `Published on ${formatMoment(publishedAt)}`;
}
