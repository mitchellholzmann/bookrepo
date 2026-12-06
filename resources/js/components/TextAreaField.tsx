import type { TextareaHTMLAttributes } from 'react';

interface Props extends TextareaHTMLAttributes<HTMLTextAreaElement> {
    label: string;
    name: string;
    hint?: string;
    error?: string;
}

export default function TextAreaField({ label, name, hint, error, ...textarea }: Props) {
    const hintId = `${name}-hint`;
    const errorId = `${name}-error`;
    const describedBy = [hint && hintId, error && errorId].filter(Boolean).join(' ');

    return (
        <div className="flex flex-col gap-1.5">
            <label htmlFor={name} className="text-sm font-medium">
                {label}
            </label>
            <textarea
                id={name}
                name={name}
                aria-invalid={error ? true : undefined}
                aria-describedby={describedBy || undefined}
                className="rounded-md border border-zinc-300 bg-white px-3 py-2 text-sm outline-offset-2 focus-visible:outline-2 focus-visible:outline-zinc-900 aria-invalid:border-red-600"
                {...textarea}
            />
            {hint && (
                <p id={hintId} className="text-sm text-zinc-600">
                    {hint}
                </p>
            )}
            {error && (
                <p id={errorId} className="text-sm text-red-700">
                    {error}
                </p>
            )}
        </div>
    );
}
