import { toAmountInput } from '../lib/money';
import Field from './Field';

interface Props {
    price?: number | null;
    currency: string;
    error?: string;
}

export default function TierPriceField({ price = null, currency, error }: Props) {
    return (
        <Field
            label={`Price per month in ${currency.toUpperCase()}`}
            name="price"
            defaultValue={toAmountInput(price)}
            inputMode="decimal"
            maxLength={10}
            hint="Leave this empty for a tier that readers cannot buy and that you only give by hand."
            error={error}
        />
    );
}
