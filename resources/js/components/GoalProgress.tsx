import { formatMoney } from '../lib/money';

interface Props {
    /** Names the bar for readers who do not see it. */
    label: string;
    collected: number;
    target: number;
    currency: string;
}

/** How far readers are with bringing the amount of a goal together. */
export default function GoalProgress({ label, collected, target, currency }: Props) {
    const part = Math.min(100, Math.round((collected / target) * 100));

    return (
        <div className="flex flex-col gap-1.5">
            <div
                role="progressbar"
                aria-label={label}
                aria-valuemin={0}
                aria-valuemax={100}
                aria-valuenow={part}
                aria-valuetext={`${formatMoney(collected, currency)} of ${formatMoney(target, currency)}`}
                className="h-2 overflow-hidden rounded-full bg-zinc-200"
            >
                <div className="h-full rounded-full bg-zinc-900" style={{ width: `${part}%` }} />
            </div>
            <p className="text-sm text-zinc-600">
                <span className="font-medium text-zinc-900">{formatMoney(collected, currency)}</span> of{' '}
                {formatMoney(target, currency)} brought together
            </p>
        </div>
    );
}
