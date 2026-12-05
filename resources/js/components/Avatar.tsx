interface Props {
    url: string | null;
    name: string;
    className?: string;
}

export default function Avatar({ url, name, className = 'size-24' }: Props) {
    if (url) {
        return <img src={url} alt="" className={`${className} shrink-0 rounded-full object-cover`} />;
    }

    return (
        <span
            aria-hidden="true"
            className={`${className} flex shrink-0 items-center justify-center rounded-full bg-zinc-200 text-2xl font-semibold text-zinc-600`}
        >
            {name.charAt(0).toUpperCase()}
        </span>
    );
}
