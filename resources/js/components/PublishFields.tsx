import { type ReactNode, useState } from 'react';

import { formatMoment, fromLocalInput, toLocalInput } from '../lib/dates';
import type { PublishState } from '../lib/publishState';

interface Props {
    state?: PublishState;
    publishedAt?: string | null;
    errors: { state?: string; publish_at?: string };
}

export default function PublishFields({ state = 'draft', publishedAt = null, errors }: Props) {
    const [chosen, setChosen] = useState(state);
    const [time, setTime] = useState(() =>
        state === 'scheduled' && publishedAt ? toLocalInput(new Date(publishedAt)) : '',
    );

    const scheduling = chosen === 'scheduled';

    return (
        <fieldset className="flex flex-col gap-3">
            <legend className="mb-3 text-sm font-medium">Publishing</legend>
            <Choice value="draft" chosen={chosen} onChoose={setChosen} label="Draft">
                Only you can see it.
            </Choice>
            <Choice value="scheduled" chosen={chosen} onChoose={setChosen} label="Scheduled">
                Comes out by itself at the time you pick.
            </Choice>
            {scheduling && (
                <div className="ml-7 flex flex-col gap-1.5">
                    <label htmlFor="publish_time" className="text-sm font-medium">
                        Time
                    </label>
                    <input
                        id="publish_time"
                        type="datetime-local"
                        value={time}
                        min={toLocalInput(new Date())}
                        onChange={(event) => setTime(event.target.value)}
                        required
                        aria-invalid={errors.publish_at ? true : undefined}
                        aria-describedby={
                            errors.publish_at ? 'publish_time-hint publish_time-error' : 'publish_time-hint'
                        }
                        className="self-start rounded-md border border-zinc-300 bg-white px-3 py-2 text-sm outline-offset-2 focus-visible:outline-2 focus-visible:outline-zinc-900 aria-invalid:border-red-600"
                    />
                    <p id="publish_time-hint" className="text-sm text-zinc-600">
                        In your own time zone.
                    </p>
                    {errors.publish_at && (
                        <p id="publish_time-error" className="text-sm text-red-700">
                            {errors.publish_at}
                        </p>
                    )}
                </div>
            )}
            <Choice value="published" chosen={chosen} onChoose={setChosen} label="Published">
                {state === 'published' && publishedAt
                    ? `Came out on ${formatMoment(publishedAt)}.`
                    : 'Comes out as soon as you save.'}
            </Choice>
            <input type="hidden" name="publish_at" value={scheduling ? fromLocalInput(time) : ''} />
            {errors.state && <p className="text-sm text-red-700">{errors.state}</p>}
        </fieldset>
    );
}

interface ChoiceProps {
    value: PublishState;
    chosen: PublishState;
    onChoose: (state: PublishState) => void;
    label: string;
    children: ReactNode;
}

function Choice({ value, chosen, onChoose, label, children }: ChoiceProps) {
    return (
        <label className="flex items-start gap-3">
            <input
                type="radio"
                name="state"
                value={value}
                checked={chosen === value}
                onChange={() => onChoose(value)}
                className="mt-1 size-4 accent-zinc-900"
            />
            <span className="flex flex-col">
                <span className="text-sm font-medium">{label}</span>
                <span className="text-sm text-zinc-600">{children}</span>
            </span>
        </label>
    );
}
