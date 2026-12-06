import { useState } from 'react';

export type ChapterAccess = 'story' | 'open' | 'tier';

interface Props {
    access?: ChapterAccess;
    minimumTierId?: number | null;
    tiers: { id: number; name: string }[];
    errors: { access?: string; minimum_tier_id?: string };
}

/** One list to choose who can read a chapter. A tier in the list stands for the access `tier` with that tier. */
export default function ChapterAccessField({ access = 'story', minimumTierId = null, tiers, errors }: Props) {
    const [chosen, setChosen] = useState(access === 'tier' ? String(minimumTierId) : access);

    const forTier = chosen !== 'story' && chosen !== 'open';
    const error = errors.access ?? errors.minimum_tier_id;

    return (
        <div className="flex flex-col gap-1.5">
            <label htmlFor="readers" className="text-sm font-medium">
                Who can read it
            </label>
            <select
                id="readers"
                value={chosen}
                onChange={(event) => setChosen(event.target.value)}
                aria-invalid={error ? true : undefined}
                aria-describedby={error ? 'readers-hint readers-error' : 'readers-hint'}
                className="self-start rounded-md border border-zinc-300 bg-white px-3 py-2 text-sm outline-offset-2 focus-visible:outline-2 focus-visible:outline-zinc-900 aria-invalid:border-red-600"
            >
                <option value="story">Readers by the early access of the story</option>
                <option value="open">Everyone, as soon as it is out</option>
                {tiers.map((tier) => (
                    <option key={tier.id} value={tier.id}>
                        Only readers with the tier {tier.name}
                    </option>
                ))}
            </select>
            <p id="readers-hint" className="text-sm text-zinc-600">
                A chapter for everyone suits the start of a story. A chapter for a tier stays closed to other readers,
                and readers with a higher tier can read it too.
            </p>
            {error && (
                <p id="readers-error" className="text-sm text-red-700">
                    {error}
                </p>
            )}
            <input type="hidden" name="access" value={forTier ? 'tier' : chosen} />
            <input type="hidden" name="minimum_tier_id" value={forTier ? chosen : ''} />
        </div>
    );
}
