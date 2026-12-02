import { useTranslation } from "react-i18next";
import { EmptyState } from "../components";
import { InfoIcon } from "../components/icons";

/** Channels planned for a later step. */
export function ComingSoon() {
  const { t } = useTranslation();
  return (
    <EmptyState
      icon={<InfoIcon size={28} />}
      title={t("comingSoon.title")}
      description={t("comingSoon.description")}
    />
  );
}
