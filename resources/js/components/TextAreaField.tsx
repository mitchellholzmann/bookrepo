import type { TextareaHTMLAttributes } from 'react';

interface Props extends TextareaHTMLAttributes<HTMLTextAreaElement> {
    label: string;
    name: string;
    error?: string;
}

export default function TextAreaField({ label, name, error, ...textarea }: Props) {
    const errorId = `${name}-error`;

    return (
        <div className="flex flex-col gap-1.5">
            <label htmlFor={name} className="text-sm font-medium">
                {label}
            </label>
            <textarea
                id={name}
                name={name}
                aria-invalid={error ? true : undefined}
                aria-describedby={error ? errorId : undefined}
                className="rounded-md border border-zinc-300 bg-white px-3 py-2 text-sm outline-offset-2 focus-visible:outline-2 focus-visible:outline-zinc-900 aria-invalid:border-red-600"
                {...textarea}
            />
            {error && (
                <p id={errorId} className="text-sm text-red-700">
                    {error}
                </p>
            )}
        </div>
    );
}
