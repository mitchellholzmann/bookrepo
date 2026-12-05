import type { InputHTMLAttributes } from 'react';

interface Props extends InputHTMLAttributes<HTMLInputElement> {
    label: string;
    name: string;
    error?: string;
}

export default function Field({ label, name, error, ...input }: Props) {
    const errorId = `${name}-error`;

    return (
        <div className="flex flex-col gap-1.5">
            <label htmlFor={name} className="text-sm font-medium">
                {label}
            </label>
            <input
                id={name}
                name={name}
                aria-invalid={error ? true : undefined}
                aria-describedby={error ? errorId : undefined}
                className="rounded-md border border-zinc-300 bg-white px-3 py-2 text-sm outline-offset-2 focus-visible:outline-2 focus-visible:outline-zinc-900 aria-invalid:border-red-600"
                {...input}
            />
            {error && (
                <p id={errorId} className="text-sm text-red-700">
                    {error}
                </p>
            )}
        </div>
    );
}
